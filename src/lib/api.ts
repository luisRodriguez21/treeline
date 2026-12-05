// Envoltorios tipados de los comandos Rust (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

export interface FileChange { path: string; orig_path: string | null; status: string; protected: boolean }
export interface Status {
  branch: string | null; head: string | null; upstream: string | null;
  ahead: number; behind: number;
  staged: FileChange[]; unstaged: FileChange[]; untracked: FileChange[]; conflicted: FileChange[];
  operation: string | null;
}
export interface DiffLine { kind: "context" | "add" | "del" | "meta"; old_no: number | null; new_no: number | null; text: string }
export interface Hunk { header: string; lines: DiffLine[] }
export interface DiffFile {
  path: string; old_path: string | null; change: string; binary: boolean;
  additions: number; deletions: number; truncated: boolean; hunks: Hunk[];
}
export interface RefLabel { name: string; kind: "head" | "local" | "remote" | "tag" }
export interface Commit { sha: string; parents: string[]; author: string; email: string; time: number; subject: string; body?: string; refs: RefLabel[] }
export interface CommitDetails { sha: string; parents: string[]; author: string; email: string; time: number; message: string; files: DiffFile[] }
export interface LocalBranch { name: string; is_head: boolean; upstream: string | null; ahead: number; behind: number; gone: boolean; sha: string; time: number; subject: string }
export interface RemoteBranch { full_name: string; name: string; sha: string; time: number; subject: string }
export interface Remote { name: string; fetch_url: string; push_url: string; provider: string; branches: RemoteBranch[] }
export interface Branches { local: LocalBranch[]; remotes: Remote[] }
export interface StashEntry { index: number; sha: string; time: number; message: string; base: string }
export interface Incoming { target: string; incoming: Commit[]; outgoing: Commit[]; files: DiffFile[] }
export type ProviderKind = "github" | "gitlab";
export interface Account { id: string; kind: ProviderKind; host: string; api_url: string; username: string; emails: string[] }
export interface Settings { accounts: Account[]; recent_repos: string[]; clone_dir: string | null }
export interface ProviderRepo { full_name: string; description: string | null; private: boolean; https_url: string; ssh_url: string; default_branch: string | null; updated_at: string | null }
export interface RepoInfo { path: string; name: string }
export interface FetchResult { remote: string; ok: boolean; error: string | null }
export interface Identity { name: string; email: string; local: boolean }
export type ConflictChunk =
  | { kind: "common"; lines: string[] }
  | { kind: "conflict"; ours: string[]; base: string[] | null; theirs: string[] };
export interface ConflictSide { label: string; sha: string | null }
export interface ConflictFile {
  path: string; ours: ConflictSide; theirs: ConflictSide; chunks: ConflictChunk[];
  has_markers: boolean; crlf: boolean; trailing_newline: boolean;
}
export type PullMode = "merge" | "rebase" | "ff-only";

export const api = {
  openRepo: (path: string) => invoke<RepoInfo>("open_repo", { path }),
  getSettings: () => invoke<Settings>("get_settings"),
  removeRecent: (path: string) => invoke<Settings>("remove_recent", { path }),

  status: (repo: string) => invoke<Status>("get_status", { repo }),
  stage: (repo: string, paths: string[]) => invoke<void>("stage", { repo, paths }),
  unstage: (repo: string, paths: string[]) => invoke<void>("unstage", { repo, paths }),
  stageAll: (repo: string) => invoke<string[]>("stage_all", { repo }),
  unstageAll: (repo: string) => invoke<void>("unstage_all", { repo }),
  commit: (repo: string, summary: string, description: string, amend: boolean) =>
    invoke<string>("commit", { repo, summary, description, amend }),
  lastMessage: (repo: string) => invoke<string>("last_message", { repo }),
  discard: (repo: string, paths: string[], untracked: string[]) => invoke<void>("discard", { repo, paths, untracked }),
  applyPatch: (repo: string, patch: string, cached: boolean, reverse: boolean) =>
    invoke<void>("apply_patch", { repo, patch, cached, reverse }),
  identity: (repo: string) => invoke<Identity>("get_identity", { repo }),
  setIdentity: (repo: string, name: string, email: string, local: boolean) =>
    invoke<void>("set_identity", { repo, name, email, local }),
  conflictFile: (repo: string, path: string) => invoke<ConflictFile>("conflict_file", { repo, path }),
  saveResolution: (repo: string, path: string, lines: string[], crlf: boolean, trailingNewline: boolean) =>
    invoke<void>("save_resolution", { repo, path, lines, crlf, trailingNewline }),
  takeSide: (repo: string, path: string, side: "ours" | "theirs") => invoke<void>("take_side", { repo, path, side }),
  pendingMessage: (repo: string) => invoke<string | null>("pending_message", { repo }),
  initRepo: (path: string) => invoke<RepoInfo>("init_repo", { path }),
  fetchAll: (repo: string) => invoke<FetchResult[]>("fetch_all", { repo }),
  watchRepo: (repo: string) => invoke<void>("watch_repo", { repo }),
  diffFile: (repo: string, path: string, staged: boolean, untracked: boolean, context?: number) =>
    invoke<DiffFile[]>("diff_file", { repo, path, staged, untracked, context: context ?? null }),

  branches: (repo: string) => invoke<Branches>("get_branches", { repo }),
  checkout: (repo: string, name: string) => invoke<void>("checkout", { repo, name }),
  checkoutRemote: (repo: string, remoteBranch: string, localName: string) =>
    invoke<void>("checkout_remote", { repo, remoteBranch, localName }),
  incomingShas: (repo: string) => invoke<string[]>("incoming_shas", { repo }),
  graph: (repo: string, limit?: number) => invoke<Commit[]>("get_graph", { repo, limit }),
  commitDetails: (repo: string, sha: string) => invoke<CommitDetails>("commit_details", { repo, sha }),

  stashList: (repo: string) => invoke<StashEntry[]>("stash_list", { repo }),
  stashPush: (repo: string, message: string, includeUntracked: boolean) =>
    invoke<void>("stash_push", { repo, message, includeUntracked }),
  stashApply: (repo: string, index: number) => invoke<void>("stash_apply", { repo, index }),
  stashPop: (repo: string, index: number) => invoke<void>("stash_pop", { repo, index }),
  stashDrop: (repo: string, index: number) => invoke<void>("stash_drop", { repo, index }),
  stashShow: (repo: string, index: number) => invoke<DiffFile[]>("stash_show", { repo, index }),

  fetch: (repo: string, remote?: string | null) => invoke<string>("fetch", { repo, remote: remote ?? null }),
  pull: (repo: string, mode: PullMode, remote?: string | null, branch?: string | null) =>
    invoke<string>("pull", { repo, mode, remote: remote ?? null, branch: branch ?? null }),
  push: (repo: string, remote?: string | null) => invoke<string>("push", { repo, remote: remote ?? null }),
  incoming: (repo: string, target?: string | null) => invoke<Incoming>("get_incoming", { repo, target: target ?? null }),

  addAccount: (kind: ProviderKind, host: string, token: string) => invoke<Settings>("add_account", { kind, host, token }),
  removeAccount: (id: string) => invoke<Settings>("remove_account", { id }),
  accountRepos: (id: string) => invoke<ProviderRepo[]>("list_account_repos", { id }),
  cloneRepo: (url: string, parent: string, name: string) => invoke<RepoInfo>("clone_repo", { url, parent, name }),
};
