// Estado global de Treeline (Svelte 5 runes).
import { listen } from "@tauri-apps/api/event";
import {
  api, type Branches, type Commit, type FetchResult, type Identity, type RepoInfo, type Settings,
  type StashEntry, type Status,
} from "./api";
import { errText } from "./util";

/** Qué muestra el panel derecho. */
export type Selection = { kind: "wip" } | { kind: "commit"; sha: string } | { kind: "stash"; index: number };

/** Qué diff ocupa el centro (null = grafo). */
export type DiffTarget =
  | { source: "worktree"; path: string; staged: boolean; untracked: boolean }
  | { source: "commit"; sha: string; path: string }
  | { source: "stash"; index: number; path: string }
  | { source: "conflict"; path: string };

export interface Toast { id: number; kind: "ok" | "error" | "info"; text: string }
export interface RemoteState { ok: boolean; error: string | null; at: number }

const AUTO_FETCH_MS = 5 * 60 * 1000;

class AppStore {
  tabs = $state<RepoInfo[]>([]);
  active = $state(-1);
  settings = $state<Settings>({ accounts: [], recent_repos: [], clone_dir: null });
  status = $state<Status | null>(null);
  branches = $state<Branches>({ local: [], remotes: [] });
  stashes = $state<StashEntry[]>([]);
  graph = $state<Commit[]>([]);
  /** Upstream commits not pulled yet. */
  incoming = $state<Set<string>>(new Set());
  identity = $state<Identity | null>(null);
  remoteState = $state<Record<string, RemoteState>>({});
  lastFetch = $state<number | null>(null);
  selection = $state<Selection>({ kind: "wip" });
  diff = $state<DiffTarget | null>(null);
  busy = $state<string | null>(null);
  progress = $state("");
  toasts = $state<Toast[]>([]);
  modal = $state<null | "clone" | "accounts" | "identity">(null);
  version = $state(0);
  /** Which provider the accounts dialog opens on. */
  accountKind = $state<"github" | "gitlab">("github");

  private toastId = 0;
  private fetchTimer: ReturnType<typeof setInterval> | null = null;
  private refreshing = false;

  get repo(): RepoInfo | null {
    return this.tabs[this.active] ?? null;
  }

  constructor() {
    listen<{ op: string; line: string }>("git-progress", (e) => (this.progress = e.payload.line));
    listen<string>("repo-changed", (e) => {
      if (e.payload === this.repo?.path) this.refresh();
    });
    window.addEventListener("focus", () => this.repo && this.refresh());
  }

  toast(kind: Toast["kind"], text: string) {
    const id = ++this.toastId;
    this.toasts.push({ id, kind, text });
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === "error" ? 9000 : 3500);
  }

  async init() {
    this.settings = await api.getSettings();
    const saved = JSON.parse(localStorage.getItem("treeline.tabs") ?? "[]") as string[];
    const savedActive = Number(localStorage.getItem("treeline.active") ?? 0);
    for (const p of saved) await this.open(p, true, false);
    if (this.tabs.length && savedActive >= 0) await this.activate(Math.min(savedActive, this.tabs.length - 1));
  }

  private persistTabs() {
    localStorage.setItem("treeline.tabs", JSON.stringify(this.tabs.map((t) => t.path)));
    localStorage.setItem("treeline.active", String(this.active));
  }

  /** Abre un repo en una pestaña (o enfoca la existente). */
  async open(path: string, silent = false, focus = true) {
    try {
      const info = await api.openRepo(path);
      let i = this.tabs.findIndex((t) => t.path === info.path);
      if (i === -1) { this.tabs.push(info); i = this.tabs.length - 1; }
      this.settings = await api.getSettings();
      if (focus) await this.activate(i);
      this.persistTabs();
    } catch (e) {
      if (!silent) this.toast("error", errText(e));
    }
  }

  async activate(i: number) {
    this.active = i;
    this.selection = { kind: "wip" };
    this.diff = null;
    this.remoteState = {};
    this.persistTabs();
    if (!this.repo) return;
    api.watchRepo(this.repo.path).catch(() => {});
    await this.refresh();
    this.fetchAll(true);
    if (this.fetchTimer) clearInterval(this.fetchTimer);
    this.fetchTimer = setInterval(() => this.fetchAll(true), AUTO_FETCH_MS);
  }

  closeTab(i: number) {
    this.tabs.splice(i, 1);
    if (this.active >= this.tabs.length) this.active = this.tabs.length - 1;
    if (this.active >= 0) this.activate(this.active);
    else { this.status = null; this.graph = []; if (this.fetchTimer) clearInterval(this.fetchTimer); }
    this.persistTabs();
  }

  showHome() {
    this.active = -1;
    this.persistTabs();
  }

  async refresh() {
    const r = this.repo?.path;
    if (!r || this.refreshing) return;
    this.refreshing = true;
    try {
      const [status, branches, stashes, graph, identity, inc] = await Promise.all([
        api.status(r), api.branches(r), api.stashList(r), api.graph(r, 2000), api.identity(r), api.incomingShas(r),
      ]);
      if (r !== this.repo?.path) return;
      Object.assign(this, { status, branches, stashes, graph, identity, incoming: new Set(inc) });
      this.version++;
    } catch (e) {
      this.toast("error", errText(e));
    } finally {
      this.refreshing = false;
    }
  }

  /** Fetch de todos los remotos; cada uno informa su propio error. */
  async fetchAll(silent = false) {
    const r = this.repo?.path;
    if (!r || (this.busy && silent)) return;
    if (!silent) { this.busy = "Fetching"; this.progress = ""; }
    try {
      const res: FetchResult[] = await api.fetchAll(r);
      const now = Date.now();
      for (const x of res) this.remoteState[x.remote] = { ok: x.ok, error: x.error, at: now };
      this.lastFetch = now;
      const failed = res.filter((x) => !x.ok);
      if (!silent) {
        if (failed.length) this.toast("error", failed.map((f) => `${f.remote}: ${f.error}`).join("\n"));
        else this.toast("ok", res.length ? "All remotes up to date" : "This repo has no remotes");
      }
    } catch (e) {
      if (!silent) this.toast("error", errText(e));
    } finally {
      if (!silent) this.busy = null;
      await this.refresh();
    }
  }

  /** Ejecuta una acción, muestra errores y refresca después. */
  async run<T>(label: string | null, fn: (repo: string) => Promise<T>, okMsg?: string): Promise<T | undefined> {
    const r = this.repo?.path;
    if (!r) return;
    if (label) { this.busy = label; this.progress = ""; }
    try {
      const out = await fn(r);
      if (okMsg) this.toast("ok", okMsg);
      return out;
    } catch (e) {
      this.toast("error", errText(e));
    } finally {
      if (label) this.busy = null;
      await this.refresh();
    }
  }
}

export const app = new AppStore();
