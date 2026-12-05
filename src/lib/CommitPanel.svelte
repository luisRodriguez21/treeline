<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type CommitDetails, type DiffFile } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { CHANGE_STATUS, STATUS_INFO, avatarColor, errText, fullDate, initials, splitPath } from "./util";

  let details = $state<CommitDetails | null>(null);
  let files = $state<DiffFile[]>([]);
  let loading = $state(false);

  const sel = $derived(app.selection);
  const stash = $derived(sel.kind === "stash" ? app.stashes.find((s) => s.index === sel.index) ?? null : null);
  const st = $derived(app.status);
  const pending = $derived(st ? st.staged.length + st.unstaged.length + st.untracked.length + st.conflicted.length : 0);

  $effect(() => {
    const r = app.repo?.path;
    const s = sel;
    app.version;
    if (!r || s.kind === "wip") return;
    loading = true;
    const p = s.kind === "commit"
      ? api.commitDetails(r, s.sha).then((d) => { details = d; files = d.files; })
      : api.stashShow(r, s.index).then((f) => { details = null; files = f; });
    p.catch((e) => app.toast("error", errText(e))).finally(() => (loading = false));
  });

  // Separa el bloque "Conflicts:" que git agrega a los mensajes de merge.
  const message = $derived.by(() => {
    const m = details?.message ?? "";
    const idx = m.search(/^#?\s*Conflicts:/m);
    if (idx === -1) return { title: m.split("\n")[0], body: m.split("\n").slice(1).join("\n").trim(), conflicts: [] as string[] };
    const before = m.slice(0, idx);
    const conflicts = m.slice(idx).split("\n").slice(1).map((l) => l.replace(/^#?\s*/, "").trim()).filter(Boolean);
    return { title: before.split("\n")[0], body: before.split("\n").slice(1).join("\n").trim(), conflicts };
  });

  const counts = $derived({
    mod: files.filter((f) => f.change === "modified").length,
    add: files.filter((f) => f.change === "added").length,
    del: files.filter((f) => f.change === "deleted").length,
    ren: files.filter((f) => f.change === "renamed").length,
  });

  function openFile(f: DiffFile) {
    if (sel.kind === "commit") app.diff = { source: "commit", sha: sel.sha, path: f.path };
    else if (sel.kind === "stash") app.diff = { source: "stash", index: sel.index, path: f.path };
  }
  const isOpen = (f: DiffFile) => app.diff && app.diff.source !== "worktree" && app.diff.path === f.path;

  async function stashAct(kind: "apply" | "pop" | "drop") {
    if (!stash) return;
    if (kind === "drop" && !(await ask("Delete this stash? This can't be undone.", { title: "Delete stash", kind: "warning", okLabel: "Delete", cancelLabel: "Cancel" }))) return;
    const i = stash.index;
    const fn = { apply: api.stashApply, pop: api.stashPop, drop: api.stashDrop }[kind];
    await app.run(null, (r) => fn(r, i), { apply: "Stash applied", pop: "Stash applied and removed", drop: "Stash deleted" }[kind]);
    if (kind !== "apply") { app.selection = { kind: "wip" }; app.diff = null; }
  }
</script>

<aside class="panel">
  {#if pending}
    <button class="pending" onclick={() => { app.selection = { kind: "wip" }; app.diff = null; }}>
      You have {pending} uncommitted change{pending === 1 ? "" : "s"}<span class="vc">View changes</span>
    </button>
  {/if}

  {#if sel.kind === "commit" && details}
    <div class="meta">
      <div class="shaline"><span>commit <b>{details.sha.slice(0, 7)}</b></span>
        {#if details.parents.length}<span class="par">parent{details.parents.length > 1 ? "s" : ""} {details.parents.map((p) => p.slice(0, 6)).join(", ")}</span>{/if}
      </div>
      <h2>{message.title}</h2>
      {#if message.body}<pre class="body">{message.body}</pre>{/if}
      {#if message.conflicts.length}
        <div class="conf"><b>Conflicts resolved in this merge</b>{#each message.conflicts as c}<span>{c}</span>{/each}</div>
      {/if}
      <div class="author">
        <span class="avatar" style="width:36px;height:36px;font-size:13px;background:{avatarColor(details.email || details.author)}">{initials(details.author)}</span>
        <span class="an"><b>{details.author}</b><span>{details.email} · {fullDate(details.time)}</span></span>
      </div>
    </div>
  {:else if stash}
    <div class="meta">
      <div class="shaline"><span>stash@&#123;{stash.index}&#125;</span><span class="par">on {stash.base.slice(0, 7)}</span></div>
      <h2>{stash.message}</h2>
      <span class="when">{fullDate(stash.time)}</span>
      <div class="sbtns">
        <button onclick={() => stashAct("apply")} title="Apply and keep the stash">Apply</button>
        <button class="primary" onclick={() => stashAct("pop")} title="Apply and delete the stash">Pop</button>
        <button class="danger" onclick={() => stashAct("drop")}>Delete</button>
      </div>
    </div>
  {/if}

  <div class="counts">
    {#if counts.mod}<span class="m">✎ {counts.mod} modified</span>{/if}
    {#if counts.add}<span class="a">+ {counts.add} added</span>{/if}
    {#if counts.del}<span class="d">− {counts.del} deleted</span>{/if}
    {#if counts.ren}<span class="r">→ {counts.ren} renamed</span>{/if}
    {#if loading}<span class="ld">Loading…</span>{/if}
  </div>
  <div class="files" role="list">
    {#each files as f (f.path + (f.old_path ?? ""))}
      {@const info = STATUS_INFO[CHANGE_STATUS[f.change] ?? "M"]}
      {@const p = splitPath(f.path)}
      <button class="file" class:sel={isOpen(f)} onclick={() => openFile(f)} title={f.path}>
        <span class="kind {info.cls}">{info.glyph}</span>
        <span class="fname"><span class="dir">{p.dir}</span>{p.file}</span>
        <span class="st"><span class="a">+{f.additions}</span> <span class="d">−{f.deletions}</span></span>
      </button>
    {/each}
  </div>
  <div class="foot"><Icon name="chevron" size={12} /> Click a file to open its diff</div>
</aside>

<style>
  .panel { width: 400px; flex: none; display: flex; flex-direction: column; background: var(--panel); min-height: 0; overflow: hidden; }
  .pending { border: 0; border-radius: 0; background: #1d3a66; color: var(--fg); padding: 10px 14px; font-size: 12px; justify-content: flex-start; }
  .vc { margin-left: auto; padding: 3px 9px; border: 1px solid var(--blue); border-radius: 5px; font-weight: 600; }
  .meta { padding: 14px; border-bottom: 1px solid var(--border); display: flex; flex-direction: column; gap: 10px; }
  .shaline { display: flex; gap: 8px; font: 12px var(--mono); color: var(--muted); }
  .shaline b { color: var(--fg); font-weight: 500; }
  .par { margin-left: auto; }
  h2 { margin: 0; font-size: 16px; line-height: 1.35; font-weight: 600; user-select: text; }
  .body { margin: 0; white-space: pre-wrap; font: 12.5px/1.5 var(--sans); color: var(--fg-2); max-height: 140px; overflow: auto; }
  .conf { display: flex; flex-direction: column; gap: 2px; padding: 10px; border-radius: 7px; background: #2a2112; border: 1px solid #5a4520; color: #f5d08a; font-size: 12px; }
  .conf span { font-family: var(--mono); font-size: 11px; word-break: break-all; }
  .author { display: flex; align-items: center; gap: 10px; }
  .an { display: flex; flex-direction: column; min-width: 0; }
  .an span { color: var(--muted); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .when { color: var(--muted); font-size: 12px; }
  .sbtns { display: flex; gap: 8px; }
  .counts { display: flex; flex-wrap: wrap; gap: 6px 14px; padding: 10px 14px 4px; font-size: 12px; }
  .m { color: var(--amber); } .a { color: var(--green); } .d { color: var(--red); } .r { color: var(--blue); } .ld { color: var(--muted); }
  .files { flex: 1; overflow: auto; min-height: 0; }
  .file { display: flex; align-items: center; gap: 9px; width: 100%; background: none; border: 0; border-radius: 0; padding: 6px 14px; color: var(--fg); font-weight: 400; text-align: left; }
  .file:hover { background: var(--hover); filter: none; }
  .file.sel { background: var(--sel); box-shadow: inset 2px 0 0 #5b9dff; }
  .fname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dir { color: var(--dim); }
  .st { font: 11px var(--mono); white-space: nowrap; }
  .foot { padding: 10px 14px; border-top: 1px solid var(--border); color: var(--dim); font-size: 12px; display: flex; gap: 6px; align-items: center; }
</style>
