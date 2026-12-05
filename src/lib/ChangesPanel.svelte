<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type FileChange } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { STATUS_INFO, avatarColor, initials, splitPath } from "./util";

  type Section = "unstaged" | "staged" | "conflicted";
  let view = $state<"path" | "tree">("path");
  let summary = $state("");
  let description = $state("");

  // Merge / cherry-pick in progress: start from the message git prepared.
  let prefilledFor = "";
  $effect(() => {
    const r = app.repo?.path;
    const op = app.status?.operation;
    const key = `${r}:${op}`;
    if (!r || !op || prefilledFor === key || summary.trim()) return;
    prefilledFor = key;
    api.pendingMessage(r).then((m) => {
      if (!m || summary.trim()) return;
      const [first, ...rest] = m.split("\n");
      summary = first;
      description = rest.join("\n").trim();
    }).catch(() => {});
  });
  let amend = $state(false);
  let committing = $state(false);

  const st = $derived(app.status);
  const unstaged = $derived<FileChange[]>(st ? [...st.unstaged, ...st.untracked] : []);
  const staged = $derived<FileChange[]>(st?.staged ?? []);
  const conflicted = $derived<FileChange[]>(st?.conflicted ?? []);
  const total = $derived(new Set([...unstaged, ...staged, ...conflicted].map((f) => f.path)).size);
  const protectedCount = $derived(unstaged.filter((f) => f.protected).length);

  const knownEmails = $derived(app.settings.accounts.flatMap((a) => a.emails.map((e) => e.toLowerCase())));
  const emailUnverified = $derived(
    !!app.identity?.email && knownEmails.length > 0 && !knownEmails.includes(app.identity.email.toLowerCase()),
  );

  function groups(files: FileChange[]) {
    if (view === "path") return [{ dir: "", files }];
    const m = new Map<string, FileChange[]>();
    for (const f of files) {
      const d = splitPath(f.path).dir || "./";
      m.set(d, [...(m.get(d) ?? []), f]);
    }
    return [...m.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([dir, files]) => ({ dir, files }));
  }

  const isSel = (section: Section, f: FileChange) =>
    app.diff?.source === "worktree" && app.diff.path === f.path && app.diff.staged === (section === "staged");

  function open(section: Section, f: FileChange) {
    if (section === "conflicted") { app.diff = { source: "conflict", path: f.path }; return; }
    app.diff = { source: "worktree", path: f.path, staged: section === "staged", untracked: f.status === "?" };
  }

  async function stage(files: FileChange[]) {
    const prot = files.filter((f) => f.protected);
    if (prot.length && !(await ask(`${prot.map((f) => f.path).join(", ")} looks sensitive (secrets, keys or logs). Stage it anyway?`, { title: "Protected file", kind: "warning", okLabel: "Stage anyway", cancelLabel: "Cancel" }))) {
      files = files.filter((f) => !f.protected);
    }
    if (files.length) await app.run(null, (r) => api.stage(r, files.map((f) => f.path)));
  }
  const unstage = (paths: string[]) => app.run(null, (r) => api.unstage(r, paths));

  async function stageAll() {
    const skipped = await app.run(null, (r) => api.stageAll(r));
    if (skipped?.length) app.toast("info", `Left out protected: ${skipped.join(", ")}`);
  }

  async function discard(files: FileChange[]) {
    const names = files.length === 1 ? files[0].path : `${files.length} files`;
    if (!(await ask(`Discard all changes in ${names}? This can't be undone.`, { title: "Discard changes", kind: "warning", okLabel: "Discard", cancelLabel: "Cancel" }))) return;
    const tracked = files.filter((f) => f.status !== "?").map((f) => f.path);
    const untracked = files.filter((f) => f.status === "?").map((f) => f.path);
    await app.run(null, (r) => api.discard(r, tracked, untracked), "Changes discarded");
    if (app.diff?.source === "worktree" && files.some((f) => f.path === (app.diff as { path: string }).path)) app.diff = null;
  }

  async function toggleAmend() {
    amend = !amend;
    if (amend && !summary.trim() && app.repo) {
      const msg = await api.lastMessage(app.repo.path).catch(() => "");
      const [first, ...rest] = msg.split("\n");
      summary = first ?? "";
      description = rest.join("\n").trim();
    }
  }

  async function commit() {
    if (!summary.trim() || (!staged.length && !amend)) return;
    if (emailUnverified && !(await ask(`${app.identity?.email} is not a verified email on your connected accounts, so this commit won't link to your profile. Commit anyway?`, { title: "Commit email", kind: "warning", okLabel: "Commit anyway", cancelLabel: "Cancel" }))) return;
    committing = true;
    const ok = await app.run(null, (r) => api.commit(r, summary, description, amend), amend ? "Commit amended" : "Committed");
    committing = false;
    if (ok) { summary = ""; description = ""; amend = false; app.diff = null; }
  }
</script>

{#snippet row(section: Section, f: FileChange, indent: boolean)}
  {@const info = STATUS_INFO[f.status] ?? STATUS_INFO.M}
  {@const p = splitPath(f.path)}
  <div class="file" class:sel={isSel(section, f)} class:indent role="listitem">
    <button class="open" onclick={() => open(section, f)} ondblclick={() => (section === "staged" ? unstage([f.path]) : stage([f]))} title={`${info.label}: ${f.path}`}>
      <span class="kind {info.cls}">{info.glyph}</span>
      <span class="fname">{#if view === "path"}<span class="dir">{p.dir}</span>{/if}{p.file}</span>
      {#if f.protected}<span class="prot" title="Protected: Stage all skips it"><Icon name="lock" size={12} /></span>{/if}
    </button>
    {#if section === "staged"}
      <button class="act" aria-label={`Unstage ${f.path}`} title="Unstage" onclick={() => unstage([f.path])}>−</button>
    {:else}
      {#if section === "unstaged"}<button class="act" aria-label={`Discard ${f.path}`} title="Discard changes" onclick={() => discard([f])}><Icon name="trash" size={12} /></button>{/if}
      <button class="act" aria-label={`Stage ${f.path}`} title="Stage" onclick={() => stage([f])}>+</button>
    {/if}
  </div>
{/snippet}

{#snippet list(section: Section, files: FileChange[])}
  <div class="list" role="list">
    {#each groups(files) as g (g.dir)}
      {#if view === "tree"}<div class="gdir">{g.dir}</div>{/if}
      {#each g.files as f (f.path)}{@render row(section, f, view === "tree")}{/each}
    {/each}
  </div>
{/snippet}

<aside class="panel">
  <div class="top">
    <span><b>{total}</b> file change{total === 1 ? "" : "s"} on</span>
    <span class="br">{st?.branch ?? "HEAD"}</span>
    <span class="seg" style="margin-left:auto">
      <button class:on={view === "path"} onclick={() => (view = "path")}><Icon name="list" size={12} />Path</button>
      <button class:on={view === "tree"} onclick={() => (view = "tree")}><Icon name="tree" size={12} />Tree</button>
    </span>
  </div>

  {#if st?.operation}
    <div class="banner">A {st.operation} is in progress. Resolve conflicts, stage the files and commit.</div>
  {/if}

  {#if conflicted.length}
    <div class="box conflicts">
      <div class="sh"><b>Conflicts</b><span class="cnt">{conflicted.length}</span></div>
      <div class="scrollbox">{@render list("conflicted", conflicted)}</div>
    </div>
  {/if}
  <!-- Unstaged and Staged always split the space in half, each with its own scroll. -->
  <div class="box">
    <div class="sh">
      <b>Unstaged</b><span class="cnt">{unstaged.length}</span>
      <button class="ok small" disabled={!unstaged.length || unstaged.length === protectedCount} onclick={stageAll}
        title={protectedCount ? `${protectedCount} protected file(s) are skipped` : ""}>
        Stage all{protectedCount ? ` (${unstaged.length - protectedCount})` : ""}
      </button>
    </div>
    <div class="scrollbox">
      {@render list("unstaged", unstaged)}
      {#if !unstaged.length}<div class="hint">Working tree clean</div>{/if}
    </div>
  </div>
  <div class="box">
    <div class="sh">
      <b>Staged</b><span class="cnt">{staged.length}</span>
      <button class="ghost small link" disabled={!staged.length} onclick={() => app.run(null, (r) => api.unstageAll(r))}>Unstage all</button>
    </div>
    <div class="scrollbox">
      {@render list("staged", staged)}
      {#if !staged.length}<div class="hint">Double-click a file or press + to stage it</div>{/if}
    </div>
  </div>

  <div class="commit">
    <button class="who ghost" onclick={() => (app.modal = "identity")} title="Change commit identity">
      <span class="avatar" style="width:22px;height:22px;font-size:9px;background:{avatarColor(app.identity?.email ?? '')}">{initials(app.identity?.name || "?")}</span>
      <span class="wn">{app.identity?.name || "No name set"} &lt;{app.identity?.email || "no email"}&gt;</span>
      {#if emailUnverified}<span class="warn"><Icon name="warn" size={12} /> not verified</span>
      {:else if knownEmails.length && app.identity?.email}<span class="ver">✓ verified</span>{/if}
    </button>
    <div class="sum">
      <input placeholder="Commit summary" aria-label="Commit summary" bind:value={summary} maxlength="200"
        onkeydown={(e) => e.key === "Enter" && (e.metaKey || e.ctrlKey) && commit()} />
      <span class="count" class:over={summary.length > 72}>{72 - summary.length}</span>
    </div>
    <textarea placeholder="Description (optional)" aria-label="Description" rows="3" bind:value={description}></textarea>
    <label class="amend"><input type="checkbox" checked={amend} onchange={toggleAmend} /> Amend previous commit</label>
    <button class="primary go" disabled={committing || !summary.trim() || (!staged.length && !amend)} onclick={commit}>
      {#if amend}Amend last commit{:else if staged.length}Commit {staged.length} file{staged.length === 1 ? "" : "s"}{:else}Stage files to commit{/if}
    </button>
  </div>
</aside>

<style>
  .panel { width: 400px; flex: none; display: flex; flex-direction: column; background: var(--panel); min-height: 0; overflow: hidden; }
  .top { display: flex; align-items: center; gap: 8px; padding: 11px 14px; border-bottom: 1px solid var(--border); }
  .br { padding: 2px 8px; border-radius: 5px; background: #1d3a66; color: #cfe1ff; font-weight: 600; font-size: 12px; max-width: 140px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .banner { margin: 10px 12px 0; padding: 8px 10px; border-radius: 7px; background: #2a2112; border: 1px solid #5a4520; color: #f5d08a; font-size: 12px; }
  .box { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; border-top: 1px solid var(--border); }
  .box.conflicts { flex: 0 1 auto; max-height: 30%; }
  .scrollbox { flex: 1; min-height: 0; overflow: auto; padding-bottom: 6px; }
  .sh { display: flex; align-items: center; gap: 8px; padding: 9px 14px; flex: none; background: var(--raised-2, #20242c); border-bottom: 1px solid var(--border); }
  .cnt { color: var(--muted); }
  .small { margin-left: auto; padding: 4px 10px; font-size: 12px; }
  .link { color: var(--blue); }
  .file { display: flex; align-items: center; padding-right: 8px; }
  .file:hover { background: var(--hover); }
  .file.sel { background: var(--sel); box-shadow: inset 2px 0 0 #5b9dff; }
  .open { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; background: none; border: 0; border-radius: 0; padding: 6px 6px 6px 14px; color: var(--fg); font-weight: 400; text-align: left; }
  .open:hover { filter: none; }
  .indent .open { padding-left: 28px; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dir { color: var(--dim); }
  .prot { color: var(--amber); display: grid; }
  .act { opacity: 0; width: 22px; height: 22px; padding: 0; justify-content: center; font-size: 14px; flex: none; margin-left: 4px; }
  .file:hover .act { opacity: 1; }
  .gdir { padding: 6px 14px 2px; color: var(--muted); font: 11px var(--mono); }
  .hint { padding: 4px 14px; color: var(--dim); font-size: 12px; }
  .commit { border-top: 1px solid var(--border); padding: 12px 14px; display: flex; flex-direction: column; gap: 9px; background: var(--raised-2); }
  .who { padding: 2px 0; font-size: 12px; font-weight: 400; justify-content: flex-start; min-width: 0; }
  .wn { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg-2); }
  .ver { margin-left: auto; color: #8be3a6; white-space: nowrap; }
  .warn { margin-left: auto; color: var(--amber); white-space: nowrap; display: inline-flex; gap: 4px; align-items: center; }
  .sum { position: relative; }
  .sum input { width: 100%; padding-right: 40px; }
  .count { position: absolute; right: 10px; top: 8px; font: 11px var(--mono); color: var(--dim); }
  .count.over { color: var(--amber); }
  textarea { resize: vertical; min-height: 60px; }
  .amend { display: flex; align-items: center; gap: 8px; color: var(--fg-2); font-size: 12px; }
  .go { height: 36px; }
</style>
