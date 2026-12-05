<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type DiffFile, type Hunk } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { CHANGE_STATUS, STATUS_INFO, errText, hunkPatch, splitPath, splitRows, withIntraline } from "./util";

  let file = $state<DiffFile | null>(null);
  let loading = $state(false);
  let full = $state(false);
  let split = $state(localStorage.getItem("treeline.split") === "1");
  let current = $state(0);
  let scroller: HTMLDivElement | undefined = $state();

  const t = $derived(app.diff);
  const worktree = $derived(t?.source === "worktree" ? t : null);

  $effect(() => {
    const r = app.repo?.path;
    const target = t;
    const f = full;
    app.version;
    if (!r || !target) return;
    loading = true;
    let p: Promise<DiffFile[]>;
    if (target.source === "worktree") p = api.diffFile(r, target.path, target.staged, target.untracked, f ? 100000 : undefined);
    else if (target.source === "commit") p = api.commitDetails(r, target.sha).then((d) => d.files);
    else if (target.source === "stash") p = api.stashShow(r, target.index);
    else return;
    p.then((fs) => {
      if (app.diff !== target) return;
      file = fs.find((x) => x.path === target.path) ?? fs[0] ?? null;
      // All of this side was staged/unstaged/discarded: follow the file to the other side, or close.
      if (target.source === "worktree" && (!file || (!file.hunks.length && !file.binary))) {
        const st = app.status;
        const other = target.staged
          ? [...(st?.unstaged ?? []), ...(st?.untracked ?? [])].find((x) => x.path === target.path)
          : st?.staged.find((x) => x.path === target.path);
        app.diff = other
          ? { source: "worktree", path: target.path, staged: !target.staged, untracked: !!st?.untracked.some((x) => x.path === target.path) && target.staged }
          : null;
        return;
      }
      if (current >= (file?.hunks.length ?? 0)) current = 0;
    })
      .catch((e) => app.toast("error", errText(e)))
      .finally(() => (loading = false));
  });

  $effect(() => localStorage.setItem("treeline.split", split ? "1" : "0"));

  const hunks = $derived((file?.hunks ?? []).map((h) => ({ h, lines: withIntraline(h.lines) })));

  function go(delta: number) {
    if (!hunks.length) return;
    current = (current + delta + hunks.length) % hunks.length;
    scroller?.querySelector(`#hunk-${current}`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  async function hunkAction(h: Hunk, action: "stage" | "unstage" | "discard") {
    if (!file) return;
    if (action === "discard" && !(await ask("Discard this hunk? This can't be undone.", { title: "Discard hunk", kind: "warning", okLabel: "Discard", cancelLabel: "Cancel" }))) return;
    const patch = hunkPatch(file, h);
    const msg = { stage: "Hunk staged", unstage: "Hunk unstaged", discard: "Hunk discarded" }[action];
    await app.run(null, (r) => api.applyPatch(r, patch, action !== "discard", action !== "stage"), msg);
  }

  async function fileAction(action: "stage" | "unstage" | "discard") {
    const w = worktree;
    if (!w) return;
    if (action === "discard" && !(await ask(`Discard all changes in ${w.path}? This can't be undone.`, { title: "Discard changes", kind: "warning", okLabel: "Discard", cancelLabel: "Cancel" }))) return;
    if (action === "stage") await app.run(null, (r) => api.stage(r, [w.path]));
    else if (action === "unstage") await app.run(null, (r) => api.unstage(r, [w.path]));
    else await app.run(null, (r) => (w.untracked ? api.discard(r, [], [w.path]) : api.discard(r, [w.path], [])), "Changes discarded");
    app.diff = null;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") app.diff = null;
    else if (e.key === "j" || (e.key === "ArrowDown" && e.altKey)) go(1);
    else if (e.key === "k" || (e.key === "ArrowUp" && e.altKey)) go(-1);
  }

  const info = $derived(file ? STATUS_INFO[CHANGE_STATUS[file.change] ?? "M"] : STATUS_INFO.M);
  const p = $derived(splitPath(t?.path ?? ""));
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape" && !(e.target as HTMLElement).closest("input, textarea")) app.diff = null; }} />

{#snippet code(l: import("./util").RenderLine | null, side: "old" | "new" | "both")}
  {#if l}
    <span class="sign">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : ""}</span>{#if l.seg}{l.seg.pre}<mark class={l.kind}>{l.seg.mid}</mark>{l.seg.post}{:else}{l.text}{/if}
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="diff" role="application" tabindex="-1" onkeydown={onKey} aria-label="Diff">
  <header>
    <span class="kind {info.cls}">{info.glyph}</span>
    <span class="path"><span class="dir">{p.dir}</span>{p.file}</span>
    {#if file}<span class="a">+{file.additions}</span><span class="d">−{file.deletions}</span>{/if}
    {#if worktree}<span class="where">{worktree.staged ? "staged" : worktree.untracked ? "new file" : "unstaged"}</span>{/if}
    <button class="ghost close" aria-label="Close diff (Esc)" title="Close (Esc)" onclick={() => (app.diff = null)}><Icon name="close" size={16} /></button>
  </header>
  <div class="tools">
    {#if worktree && !worktree.untracked}
      <span class="seg"><button class:on={!full} onclick={() => (full = false)}>Diff</button><button class:on={full} onclick={() => (full = true)}>Full file</button></span>
    {/if}
    <span class="seg"><button class:on={!split} onclick={() => (split = false)}>Unified</button><button class:on={split} onclick={() => (split = true)}>Side by side</button></span>
    <button aria-label="Previous change" title="Previous change (k)" onclick={() => go(-1)} disabled={hunks.length < 2}><Icon name="up" size={14} /></button>
    <button aria-label="Next change" title="Next change (j)" onclick={() => go(1)} disabled={hunks.length < 2}><Icon name="down" size={14} /></button>
    <span class="cnt">{hunks.length ? `change ${current + 1} of ${hunks.length}` : ""}</span>
    {#if worktree}
      <span class="right">
        {#if worktree.staged}
          <button onclick={() => fileAction("unstage")}>Unstage file</button>
        {:else}
          <button class="danger" onclick={() => fileAction("discard")}>Discard file</button>
          <button class="ok" onclick={() => fileAction("stage")}>Stage file</button>
        {/if}
      </span>
    {/if}
  </div>

  <div class="body" bind:this={scroller}>
    {#if loading && !file}<div class="msg">Loading…</div>{/if}
    {#if file?.binary}<div class="msg">Binary file. No text diff to show.</div>{/if}
    {#if file && !file.binary && !hunks.length}<div class="msg">No content changes (mode or rename only).</div>{/if}
    {#each hunks as { h, lines }, hi}
      <div class="hunk" id={`hunk-${hi}`} class:cur={hi === current}>
        <div class="hh">
          <span class="hdr">{h.header}</span>
          {#if worktree && !worktree.untracked && !full}
            <span class="hact">
              {#if worktree.staged}
                <button onclick={() => hunkAction(h, "unstage")}>Unstage hunk</button>
              {:else}
                <button class="danger" onclick={() => hunkAction(h, "discard")}>Discard hunk</button>
                <button class="ok" onclick={() => hunkAction(h, "stage")}>Stage hunk</button>
              {/if}
            </span>
          {/if}
        </div>
        {#if split}
          {#each splitRows(lines) as row}
            <div class="srow">
              <div class="half {row.left?.kind === 'del' ? 'del' : row.left ? '' : 'none'}"><span class="no">{row.left?.old_no ?? ""}</span><span class="code">{@render code(row.left?.kind === "add" ? null : row.left, "old")}</span></div>
              <div class="half {row.right?.kind === 'add' ? 'add' : row.right ? '' : 'none'}"><span class="no">{row.right?.new_no ?? ""}</span><span class="code">{@render code(row.right?.kind === "del" ? null : row.right, "new")}</span></div>
            </div>
          {/each}
        {:else}
          {#each lines as l}
            <div class="line {l.kind}"><span class="no">{l.old_no ?? ""}</span><span class="no">{l.new_no ?? ""}</span><span class="code">{@render code(l, "both")}</span></div>
          {/each}
        {/if}
      </div>
    {/each}
    {#if file?.truncated}<div class="msg">Diff truncated: the file is very large.</div>{/if}
  </div>
</div>

<style>
  .diff { flex: 1; min-height: 0; display: flex; flex-direction: column; min-width: 0; border-right: 1px solid var(--border-2); outline: none; }
  header { display: flex; align-items: center; gap: 10px; padding: 9px 14px; border-bottom: 1px solid var(--border); background: var(--panel); font: 13px var(--mono); }
  .path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dir { color: var(--dim); }
  .a { color: var(--green); font-size: 12px; } .d { color: var(--red); font-size: 12px; }
  .where { font: 11px var(--sans); color: var(--muted); border: 1px solid var(--border-2); border-radius: 4px; padding: 0 6px; }
  .close { margin-left: auto; padding: 4px; color: var(--muted); }
  .tools { display: flex; align-items: center; gap: 8px; padding: 8px 14px; border-bottom: 1px solid var(--border); flex-wrap: wrap; }
  .tools > button { padding: 4px 8px; }
  .cnt { color: var(--muted); font-size: 12px; }
  .right { margin-left: auto; display: flex; gap: 8px; }
  .right button { font-size: 12px; padding: 5px 10px; }
  .body { flex: 1; overflow: auto; padding: 12px 14px 40px; }
  .msg { padding: 30px; text-align: center; color: var(--muted); }
  .hunk { border: 1px solid var(--border); border-radius: 8px; overflow: hidden; margin-bottom: 14px; font: 12.5px/21px var(--mono); }
  .hunk.cur { border-color: #34507d; }
  .hh { display: flex; align-items: center; gap: 8px; padding: 5px 10px; background: var(--hunk); color: var(--blue); position: sticky; top: -12px; z-index: 1; }
  .hdr { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hact { margin-left: auto; display: flex; gap: 6px; }
  .hact button { font: 600 11px var(--sans); padding: 3px 8px; }
  .line, .half { display: flex; }
  .line.add, .half.add { background: var(--add-bg); }
  .line.del, .half.del { background: var(--del-bg); }
  .half.none { background: repeating-linear-gradient(135deg, transparent 0 6px, #ffffff06 6px 12px); }
  .line.meta { color: var(--muted); font-style: italic; }
  .srow { display: grid; grid-template-columns: 1fr 1fr; }
  .srow .half:first-child { border-right: 1px solid var(--border); }
  .no { width: 44px; flex: none; text-align: right; padding-right: 8px; color: #5f6878; user-select: none; }
  .code { white-space: pre-wrap; overflow-wrap: anywhere; color: #d5dae3; padding-right: 10px; min-width: 0; }
  .sign { display: inline-block; width: 14px; color: var(--muted); user-select: none; }
  .add .sign { color: var(--green); } .del .sign { color: var(--red); }
  mark { color: inherit; border-radius: 3px; }
  mark.add { background: var(--add-hl); } mark.del { background: var(--del-hl); }
</style>
