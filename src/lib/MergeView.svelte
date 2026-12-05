<script lang="ts">
  import { ask } from "@tauri-apps/plugin-dialog";
  import { tick } from "svelte";
  import { api, type ConflictFile } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { errText, splitPath } from "./util";

  type Pick = "ours" | "theirs";
  interface Row { no: number | null; text: string; c: number | null; first: boolean; empty?: boolean }

  let file = $state<ConflictFile | null>(null);
  let loading = $state(true);
  let saving = $state(false);
  /** Per conflict: the sides taken, in the order they were clicked. */
  let picks = $state<Pick[][]>([]);
  /** Per conflict: hand-edited text that overrides the picks. */
  let custom = $state<(string | null)[]>([]);
  let editing = $state<number | null>(null);
  let current = $state(0);
  let paneA: HTMLDivElement | undefined = $state();
  let paneB: HTMLDivElement | undefined = $state();
  let paneOut: HTMLDivElement | undefined = $state();

  const target = $derived(app.diff?.source === "conflict" ? app.diff : null);

  $effect(() => {
    const r = app.repo?.path;
    const t = target;
    if (!r || !t) return;
    loading = true;
    api.conflictFile(r, t.path)
      .then((f) => {
        file = f;
        const n = f.chunks.filter((c) => c.kind === "conflict").length;
        picks = Array.from({ length: n }, () => []);
        custom = Array.from({ length: n }, () => null);
        current = 0;
      })
      .catch((e) => app.toast("error", errText(e)))
      .finally(() => (loading = false));
  });

  const conflicts = $derived(file?.chunks.filter((c) => c.kind === "conflict") ?? []);
  const resolved = $derived(picks.filter((p, i) => p.length > 0 || custom[i] !== null).length);

  function linesFor(i: number): string[] | null {
    const c = conflicts[i];
    if (!c || c.kind !== "conflict") return null;
    if (custom[i] !== null) return custom[i]!.split("\n");
    if (!picks[i]?.length) return null;
    return picks[i].flatMap((s) => (s === "ours" ? c.ours : c.theirs));
  }

  function sideRows(side: Pick): Row[] {
    const rows: Row[] = [];
    let no = 1, ci = 0;
    for (const ch of file?.chunks ?? []) {
      if (ch.kind === "common") { for (const t of ch.lines) rows.push({ no: no++, text: t, c: null, first: false }); continue; }
      const ls = side === "ours" ? ch.ours : ch.theirs;
      if (!ls.length) rows.push({ no: null, text: "(no lines on this side)", c: ci, first: true, empty: true });
      ls.forEach((t, k) => rows.push({ no: no++, text: t, c: ci, first: k === 0 }));
      ci++;
    }
    return rows;
  }

  const rowsA = $derived(sideRows("ours"));
  const rowsB = $derived(sideRows("theirs"));

  /** Output rows; an unresolved conflict renders as a single placeholder row. */
  const rowsOut = $derived.by(() => {
    const rows: (Row & { pending?: boolean; edit?: boolean })[] = [];
    let no = 1, ci = 0;
    for (const ch of file?.chunks ?? []) {
      if (ch.kind === "common") { for (const t of ch.lines) rows.push({ no: no++, text: t, c: null, first: false }); continue; }
      const ls = linesFor(ci);
      if (editing === ci) rows.push({ no: null, text: "", c: ci, first: true, edit: true });
      else if (ls === null) rows.push({ no: null, text: `Conflict ${ci + 1}: pick A, B or both above`, c: ci, first: true, pending: true });
      else if (!ls.length) rows.push({ no: null, text: "(removed)", c: ci, first: true, empty: true });
      else ls.forEach((t, k) => rows.push({ no: no++, text: t, c: ci, first: k === 0 }));
      ci++;
    }
    return rows;
  });

  function toggle(i: number, side: Pick) {
    custom[i] = null;
    const p = picks[i];
    picks[i] = p.includes(side) ? p.filter((s) => s !== side) : [...p, side];
    current = i;
  }

  function takeAll(side: Pick) {
    const all = picks.every((p) => p.length === 1 && p[0] === side);
    picks = picks.map(() => (all ? [] : [side]));
    custom = custom.map(() => null);
  }

  async function go(delta: number) {
    if (!conflicts.length) return;
    current = (current + delta + conflicts.length) % conflicts.length;
    await tick();
    for (const pane of [paneA, paneB, paneOut]) {
      const el = pane?.querySelector<HTMLElement>(`[data-c="${current}"]`);
      if (pane && el) pane.scrollTo({ top: el.offsetTop - pane.clientHeight / 3, behavior: "smooth" });
    }
  }

  function startEdit(i: number) {
    custom[i] = (linesFor(i) ?? []).join("\n");
    editing = i;
  }

  function output(): string[] {
    const out: string[] = [];
    let ci = 0;
    for (const ch of file?.chunks ?? []) {
      if (ch.kind === "common") out.push(...ch.lines);
      else out.push(...(linesFor(ci++) ?? []));
    }
    return out;
  }

  async function save() {
    const r = app.repo?.path;
    if (!r || !file) return;
    if (resolved < conflicts.length) {
      app.toast("error", `${conflicts.length - resolved} conflict(s) still need a choice.`);
      go(0);
      return;
    }
    saving = true;
    const f = file;
    await app.run(null, (repo) => api.saveResolution(repo, f.path, output(), f.crlf, f.trailing_newline), `Resolved ${f.path} and staged it. Commit when you're ready.`);
    saving = false;
    app.diff = null;
  }

  async function takeWhole(side: Pick) {
    if (!file) return;
    const f = file;
    const name = side === "ours" ? `A (${f.ours.label})` : `B (${f.theirs.label})`;
    if (!(await ask(`Use the whole file from ${name}? The other side's changes to this file are dropped.`, { title: "Resolve with one side", kind: "warning", okLabel: "Use it", cancelLabel: "Cancel" }))) return;
    await app.run(null, (repo) => api.takeSide(repo, f.path, side), `Resolved ${f.path} with ${name}`);
    app.diff = null;
  }

  function onKey(e: KeyboardEvent) {
    if ((e.target as HTMLElement).tagName === "TEXTAREA") return;
    if (e.key === "Escape") app.diff = null;
    else if (e.key === "j") go(1);
    else if (e.key === "k") go(-1);
    else if ((e.metaKey || e.ctrlKey) && e.key === "s") { e.preventDefault(); save(); }
  }

  const p = $derived(splitPath(target?.path ?? ""));
  const allA = $derived(picks.length > 0 && picks.every((x) => x.length === 1 && x[0] === "ours"));
  const allB = $derived(picks.length > 0 && picks.every((x) => x.length === 1 && x[0] === "theirs"));
</script>

<svelte:window onkeydown={onKey} />

{#snippet pane(rows: Row[], side: Pick, el: "a" | "b")}
  {#each rows as r}
    {@const on = r.c !== null && picks[r.c]?.includes(side)}
    <div class="ln" class:conf={r.c !== null} class:on class:cur={r.c === current} class:empty={r.empty} data-c={r.first ? r.c : undefined}>
      <span class="ck">
        {#if r.first && r.c !== null}
          {@const ci = r.c}
          <input type="checkbox" checked={on} onchange={() => toggle(ci, side)} aria-label={`Take ${el.toUpperCase()} for conflict ${ci + 1}`} />
          {#if on && picks[ci].length === 2}<span class="ord">{picks[ci].indexOf(side) + 1}</span>{/if}
        {/if}
      </span>
      <span class="no">{r.no ?? ""}</span>
      <span class="tx">{r.text}</span>
    </div>
  {/each}
{/snippet}

<section class="merge">
  <header>
    <Icon name="warn" size={16} />
    <span class="path"><span class="dir">{p.dir}</span>{p.file}</span>
    <span class="count">{conflicts.length} conflict{conflicts.length === 1 ? "" : "s"} · {resolved} resolved</span>
    <div class="grow"></div>
    <button class="primary" disabled={saving || loading || !file?.has_markers} onclick={save} title="Write the output and stage the file (⌘S)"><Icon name="check" size={14} /> Save</button>
    <button class="ghost close" aria-label="Close (Esc)" onclick={() => (app.diff = null)}><Icon name="close" size={16} /></button>
  </header>

  {#if loading}
    <p class="hint">Loading…</p>
  {:else if file && !file.has_markers}
    <div class="whole">
      <p>Git left no text markers in this file (binary file, or deleted on one side). Pick which version to keep:</p>
      <div class="row">
        <button class="sideA" onclick={() => takeWhole("ours")}><b>A</b> Keep {file.ours.label}{file.ours.sha ? ` (${file.ours.sha})` : ""}</button>
        <button class="sideB" onclick={() => takeWhole("theirs")}><b>B</b> Keep {file.theirs.label}{file.theirs.sha ? ` (${file.theirs.sha})` : ""}</button>
      </div>
    </div>
  {:else if file}
    <div class="top">
      <div class="col a">
        <div class="colhead">
          <input type="checkbox" checked={allA} onchange={() => takeAll("ours")} aria-label="Take A for every conflict" />
          <span class="badge">A</span>
          <span>{file.ours.sha ? `Commit ${file.ours.sha} on` : "Current"} <b>{file.ours.label}</b></span>
        </div>
        <div class="code" bind:this={paneA}>{@render pane(rowsA, "ours", "a")}</div>
      </div>
      <div class="col b">
        <div class="colhead">
          <input type="checkbox" checked={allB} onchange={() => takeAll("theirs")} aria-label="Take B for every conflict" />
          <span class="badge">B</span>
          <span>{file.theirs.sha ? `Commit ${file.theirs.sha} on` : "Incoming"} <b>{file.theirs.label}</b></span>
        </div>
        <div class="code" bind:this={paneB}>{@render pane(rowsB, "theirs", "b")}</div>
      </div>
    </div>

    <div class="outhead">
      <b>Output</b>
      <span class="nav">
        conflict {conflicts.length ? current + 1 : 0} of {conflicts.length}
        <button class="ghost" aria-label="Previous conflict (k)" onclick={() => go(-1)}><Icon name="up" size={14} /></button>
        <button class="ghost" aria-label="Next conflict (j)" onclick={() => go(1)}><Icon name="down" size={14} /></button>
      </span>
      <span class="tip">Tick A, B or both. Both go in the order you tick them.</span>
    </div>
    <div class="code out" bind:this={paneOut}>
      {#each rowsOut as r}
        {#if r.edit && r.c !== null}
          {@const ci = r.c}
            <div class="edit" data-c={ci}>
              <!-- svelte-ignore a11y_autofocus -->
              <textarea autofocus rows={Math.max(3, (custom[ci] ?? "").split("\n").length)} bind:value={custom[ci]}></textarea>
              <button class="ok" onclick={() => (editing = null)}>Done</button>
            </div>
        {:else}
          <div class="ln" class:res={r.c !== null && !r.pending} class:pending={r.pending} class:cur={r.c === current} class:empty={r.empty} data-c={r.first ? r.c : undefined}>
            <span class="ck">
              {#if r.first && r.c !== null}
                {@const ci = r.c}
                <button class="ghost tiny" title="Edit this part by hand" onclick={() => startEdit(ci)}>✎</button>
              {/if}
            </span>
            <span class="no">{r.no ?? ""}</span>
            <span class="tx">{r.text}</span>
          </div>
        {/if}
      {/each}
    </div>
  {/if}
</section>

<style>
  .merge { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 10px; padding: 8px 14px; border-bottom: 1px solid var(--border); color: var(--amber); }
  .path { font: 13px var(--mono); color: var(--fg); }
  .dir { color: var(--dim); }
  .count { color: var(--muted); font-size: 12px; }
  .grow { flex: 1; }
  .close { color: var(--muted); padding: 4px; }
  .hint { padding: 16px; color: var(--muted); }
  .top { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1fr; border-bottom: 1px solid var(--border); }
  .col { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .col.a { border-right: 1px solid var(--border); --side: #2bb6d6; --side-bg: #0f3440; --side-dim: #0f252d; }
  .col.b { --side: #f5b451; --side-bg: #3d2f12; --side-dim: #2a2212; }
  .colhead { display: flex; align-items: center; gap: 8px; padding: 8px 12px; font-size: 13px; color: var(--muted); }
  .colhead b { color: var(--side); font-style: italic; }
  .badge { width: 20px; height: 20px; border: 1.5px solid var(--side); color: var(--side); border-radius: 4px; display: grid; place-items: center; font: 700 11px var(--mono); }
  .code { flex: 1; min-height: 0; overflow: auto; font: 12px/20px var(--mono); padding-bottom: 12px; position: relative; }
  .out { flex: 1; --side: #d04fd0; }
  .ln { display: flex; min-height: 20px; }
  .ck { width: 26px; flex: none; display: flex; align-items: center; justify-content: center; position: relative; }
  .ck input { margin: 0; accent-color: var(--side); }
  .ord { position: absolute; right: -2px; top: -3px; font: 700 9px var(--sans); color: var(--side); }
  .no { width: 36px; flex: none; text-align: right; padding-right: 10px; color: #586072; }
  .tx { white-space: pre-wrap; overflow-wrap: anywhere; color: #d5dae3; padding-right: 10px; flex: 1; min-width: 0; }
  .ln.conf { background: var(--side-dim); box-shadow: inset 3px 0 var(--side); }
  .ln.conf.on { background: var(--side-bg); }
  .ln.empty .tx { color: var(--dim); font-style: italic; }
  .ln.res { background: #3a1a3d; box-shadow: inset 3px 0 #d04fd0; }
  .ln.pending { background: #2a1d10; box-shadow: inset 3px 0 var(--amber); }
  .ln.pending .tx { color: var(--amber); font-family: var(--sans); }
  .ln.cur.conf, .ln.cur.res, .ln.cur.pending { filter: brightness(1.25); }
  .outhead { display: flex; align-items: center; gap: 14px; padding: 6px 14px; border-bottom: 1px solid var(--border); }
  .outhead b { font-size: 15px; font-weight: 500; }
  .nav { display: flex; align-items: center; gap: 2px; color: var(--blue); font-size: 12px; }
  .nav button { padding: 2px 6px; color: var(--blue); }
  .tip { margin-left: auto; color: var(--dim); font-size: 11px; }
  .tiny { padding: 0 4px; font-size: 11px; color: var(--dim); }
  .edit { display: flex; gap: 8px; padding: 4px 10px 4px 62px; background: #3a1a3d; align-items: flex-start; }
  .edit textarea { flex: 1; font: 12px/20px var(--mono); resize: vertical; }
  .whole { padding: 20px; color: var(--muted); }
  .row { display: flex; gap: 10px; }
  .sideA b { color: #2bb6d6; } .sideB b { color: var(--amber); }
</style>
