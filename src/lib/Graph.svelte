<script lang="ts">
  // Grafo de commits: carriles de color, avatar del autor, etiquetas de rama
  // (local / remoto) y filas especiales para // WIP y los stashes.
  import type { Commit } from "./api";
  import { edgePath, laneColor, layoutGraph } from "./graph";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { avatarColor, fullDate, initials, timeAgo } from "./util";

  let { query = "" }: { query?: string } = $props();

  const ROW = 34;
  const COL = 22;
  const REFW = 190;
  let scrollTop = $state(0);
  let viewH = $state(600);

  type Row = Commit & { kind: "wip" | "stash" | "commit"; stashIndex?: number };

  const st = $derived(app.status);
  const wipCount = $derived(st ? { mod: st.staged.length + st.unstaged.length + st.conflicted.length, add: st.untracked.length } : { mod: 0, add: 0 });

  const rows = $derived.by<Row[]>(() => {
    const q = query.trim().toLowerCase();
    const base: Row[] = app.graph.map((c) => ({ ...c, kind: "commit" }));
    if (q) {
      return base.filter((c) => c.subject.toLowerCase().includes(q) || c.author.toLowerCase().includes(q) ||
        c.email.toLowerCase().includes(q) || c.sha.startsWith(q) || c.refs.some((r) => r.name.toLowerCase().includes(q)));
    }
    const out: Row[] = [];
    // // WIP goes right above the commit you're on, so anything above it is new work you haven't pulled.
    const wip: Row | null = wipCount.mod + wipCount.add > 0 && st?.head
      ? { sha: "WIP", parents: [st.head], author: "", email: "", time: 0, subject: "// WIP", refs: [], kind: "wip" }
      : null;
    const headIdx = st?.head ? base.findIndex((c) => c.sha === st.head) : -1;
    if (wip && headIdx === -1) out.push(wip);
    // Stashes como nodos punteados justo encima del commit en el que se guardaron.
    const byBase = new Map<string, Row[]>();
    for (const s of app.stashes) {
      const r: Row = { sha: `stash:${s.index}`, parents: [s.base], author: "", email: "", time: s.time, subject: s.message, refs: [], kind: "stash", stashIndex: s.index };
      byBase.set(s.base, [...(byBase.get(s.base) ?? []), r]);
    }
    for (const c of base) {
      if (wip && c.sha === st?.head) out.push(wip);
      for (const s of byBase.get(c.sha) ?? []) out.push(s);
      out.push(c);
    }
    return out;
  });

  const layout = $derived(layoutGraph(rows));
  const showGraph = $derived(!query.trim());
  const gw = $derived(showGraph ? Math.min(layout.width, 14) * COL + 12 : 0);

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 10));
  const last = $derived(Math.min(rows.length, Math.ceil((scrollTop + viewH) / ROW) + 10));
  const visible = $derived(rows.slice(first, last).map((r, k) => ({ r, i: first + k })));
  const visEdges = $derived(layout.edges.filter((e) => e.fromRow <= last && (e.toRow < 0 ? rows.length : e.toRow) >= first));

  // Etiquetas agrupadas por nombre: "main" local + "origin/main" = una sola etiqueta con dos iconos.
  const providerOf = $derived(new Map(app.branches.remotes.map((r) => [r.name, r.provider])));
  function labels(c: Row) {
    const groups = new Map<string, { name: string; head: boolean; local: boolean; remotes: string[]; tag: boolean }>();
    for (const r of c.refs) {
      if (r.kind === "tag") { groups.set(`tag:${r.name}`, { name: r.name, head: false, local: false, remotes: [], tag: true }); continue; }
      let name = r.name, remote: string | null = null;
      if (r.kind === "remote") {
        const rn = [...providerOf.keys()].sort((a, b) => b.length - a.length).find((n) => r.name.startsWith(n + "/"));
        if (rn) { remote = rn; name = r.name.slice(rn.length + 1); }
      }
      const g = groups.get(name) ?? { name, head: false, local: false, remotes: [], tag: false };
      if (r.kind === "head") { g.head = true; g.local = true; }
      if (r.kind === "local") g.local = true;
      if (remote) g.remotes.push(remote);
      groups.set(name, g);
    }
    return [...groups.values()].sort((a, b) => Number(b.head) - Number(a.head) || Number(b.local) - Number(a.local));
  }

  const isSel = (r: Row) =>
    (r.kind === "wip" && app.selection.kind === "wip") ||
    (r.kind === "commit" && app.selection.kind === "commit" && app.selection.sha === r.sha) ||
    (r.kind === "stash" && app.selection.kind === "stash" && app.selection.index === r.stashIndex);

  function pick(r: Row) {
    app.diff = null;
    if (r.kind === "wip") app.selection = { kind: "wip" };
    else if (r.kind === "stash") app.selection = { kind: "stash", index: r.stashIndex! };
    else app.selection = { kind: "commit", sha: r.sha };
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const idx = rows.findIndex(isSel);
    const next = rows[Math.max(0, Math.min(rows.length - 1, idx + (e.key === "ArrowDown" ? 1 : -1)))];
    if (next) pick(next);
  }
</script>

<section class="graph">
  <div class="head">
    <span class="c-ref">BRANCH / TAG</span>
    <span style="width:{Math.max(gw, 60)}px">GRAPH</span>
    <span class="c-msg">COMMIT MESSAGE</span>
    <span class="c-who">AUTHOR</span>
    <span class="c-when">DATE</span>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="scroll" bind:clientHeight={viewH} onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)} tabindex="0" onkeydown={onKey} role="listbox" aria-label="Commits">
    <div class="inner" style="height:{rows.length * ROW}px">
      {#if showGraph}
        <svg class="lanes" width={gw} height={rows.length * ROW} style="left:{REFW}px" aria-hidden="true">
          {#each visEdges as e}
            <path d={edgePath(e, ROW, COL, rows.length)} stroke={laneColor(e.color)} stroke-dasharray={rows[e.fromRow]?.kind === "commit" ? "" : "3 3"} />
          {/each}
          {#each visible as { r, i } (r.sha)}
            {@const cx = layout.cols[i] * COL + COL / 2 + 4}
            {@const cy = i * ROW + ROW / 2}
            {@const col = laneColor(layout.colors[i])}
            {#if r.kind === "wip"}
              <circle {cx} {cy} r="9" fill="var(--bg)" stroke={col} stroke-width="2" stroke-dasharray="3 3" />
            {:else if r.kind === "stash"}
              <rect x={cx - 7} y={cy - 7} width="14" height="14" rx="3" fill="var(--bg)" stroke="var(--muted)" stroke-width="1.5" stroke-dasharray="3 2" />
            {:else if r.parents.length > 1}
              <circle {cx} {cy} r="5" fill={col} />
            {:else}
              <circle {cx} {cy} r="12" fill={avatarColor(r.email || r.author)} stroke={col} stroke-width="2.5" />
              <text x={cx} y={cy + 3.5} text-anchor="middle" font-size="9.5" font-weight="700" fill="#0e1014">{initials(r.author)}</text>
            {/if}
          {/each}
        </svg>
      {/if}
      {#each visible as { r, i } (r.sha)}
        {@const lc = laneColor(layout.colors[i] ?? 0)}
        {@const nx = showGraph ? REFW + layout.cols[i] * COL + COL / 2 + 4 : 0}
        {@const labs = labels(r)}
        <button class="row" class:sel={isSel(r)} class:wip={r.kind === "wip"} class:band={showGraph && r.kind === "commit"} style="top:{i * ROW}px;--lc:{lc};--nx:{nx}px" onclick={() => pick(r)}>
          {#if showGraph && labs.length}<span class="conn" style="width:{nx - 10}px"></span>{/if}
          <span class="c-ref">
            {#each labs.slice(0, 1) as g}
              <span class="ref" class:head={g.head} class:tag={g.tag} style={g.tag ? "" : `--c:${laneColor(layout.colors[i] ?? 0)}`}>
                {#if g.head}<Icon name="check" size={11} />{/if}
                <span class="rn">{!g.local && !g.tag && g.remotes.length === 1 && g.remotes[0] !== "origin" ? `${g.remotes[0]}/${g.name}` : g.name}</span>
                {#if g.local}<Icon name="laptop" size={12} title="Local" />{/if}
                {#each g.remotes as rm}<Icon name={providerOf.get(rm) === "gitlab" ? "gitlab" : "cloud"} size={12} title={rm} />{/each}
              </span>
            {/each}
            {#if labs.length > 1}<span class="more" title={labs.slice(1).map((g) => g.name).join(", ")}>+{labs.length - 1}</span>{/if}
          </span>
          <span style="width:{Math.max(gw, 60)}px;flex:none"></span>
          {#if r.kind === "wip"}
            <span class="c-msg mono">// WIP<span class="wipc"><span class="m">✎ {wipCount.mod}</span><span class="a">+ {wipCount.add}</span></span></span>
            <span class="c-who"></span><span class="c-when"></span>
          {:else}
            <span class="c-msg" class:stash={r.kind === "stash"} class:incoming={app.incoming.has(r.sha)} class:merge={r.parents.length > 1} title={r.body ? `${r.subject}\n\n${r.body.replaceAll(" | ", "\n")}` : r.subject}>{#if app.incoming.has(r.sha)}<span class="inc" title="Not pulled yet">↓</span>{/if}{r.subject}{#if r.body}<span class="bodytxt">{r.body}</span>{/if}</span>
            <span class="c-who">{r.author}</span>
            <span class="c-when" title={r.time ? fullDate(r.time) : ""}>{r.time ? timeAgo(r.time) : ""}</span>
          {/if}
        </button>
      {/each}
    </div>
    {#if !rows.length}
      <div class="empty">{query ? "No commits match your search." : "No commits yet. Stage some files and make the first one."}</div>
    {/if}
  </div>
</section>

<style>
  .graph { flex: 1; min-height: 0; display: flex; flex-direction: column; min-width: 0; border-right: 1px solid var(--border-2); }
  .head { height: 28px; flex: none; display: flex; align-items: center; font: 500 11px var(--mono); color: var(--muted); letter-spacing: .06em; border-bottom: 1px solid var(--border); background: #1c1f25; }
  .c-ref { width: 190px; padding-left: 12px; flex: none; display: flex; gap: 4px; align-items: center; overflow: hidden; }
  .c-msg { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .c-who { width: 120px; flex: none; color: var(--muted); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .c-when { width: 92px; flex: none; text-align: right; padding-right: 14px; color: var(--muted); font-size: 12px; }
  .scroll { flex: 1; overflow: auto; position: relative; outline: none; }
  .inner { position: relative; min-width: 640px; }
  .lanes { position: absolute; top: 0; z-index: 1; pointer-events: none; }
  .lanes path { fill: none; stroke-width: 2; }
  .row { position: absolute; left: 0; right: 0; height: 34px; display: flex; align-items: center; background: none; border: 0; border-radius: 0; border-bottom: 1px solid #262a33; padding: 0; color: var(--fg); font-weight: 400; text-align: left; }
  .row.band { background: linear-gradient(90deg, transparent 0 var(--nx), color-mix(in srgb, var(--lc) 7%, transparent) var(--nx)); }
  .row:hover { background: var(--hover); filter: none; }
  .row.band:hover { background: linear-gradient(90deg, var(--hover) 0 var(--nx), color-mix(in srgb, var(--lc) 15%, transparent) var(--nx)); }
  .row.sel, .row.band.sel { background: linear-gradient(90deg, #2c3d5c 0 var(--nx), color-mix(in srgb, var(--lc) 34%, #253047) var(--nx)); }
  .conn { position: absolute; left: 10px; top: 50%; height: 2px; margin-top: -1px; background: var(--lc); opacity: .85; z-index: 0; }
  .c-ref { position: relative; z-index: 1; }
  .inc { display: inline-grid; place-items: center; width: 16px; height: 16px; margin-right: 7px; border-radius: 4px; background: #1f4f8f; color: #cfe1ff; font-size: 11px; font-weight: 700; vertical-align: 1px; }
  .bodytxt { color: var(--dim); margin-left: 10px; font-size: 12px; }
  .c-msg.merge { color: var(--fg-2); }
  .row.wip { background: #222c3b; }
  .row.wip.sel { background: #2a3d5c; }
  .mono { font-family: var(--mono); color: var(--muted); }
  .wipc { margin-left: 14px; display: inline-flex; gap: 10px; }
  .wipc .m { color: var(--amber); } .wipc .a { color: var(--green); }
  .stash { color: var(--fg-2); font-style: italic; }
  .ref { display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 6px; border-radius: 5px; font-size: 12px; font-weight: 600; white-space: nowrap; max-width: 148px; color: var(--fg); border: 1px solid var(--c, var(--border-2)); background: color-mix(in srgb, var(--c, #262b35) 28%, var(--bg)); }
  .ref .rn { overflow: hidden; text-overflow: ellipsis; }
  .ref.head { color: #fff; }
  .ref.tag { border-color: var(--amber); color: var(--amber); background: #1f1a10; }
  .more { font-size: 11px; font-weight: 600; color: var(--fg-2); background: color-mix(in srgb, var(--lc) 28%, var(--bg)); border: 1px solid var(--lc); border-radius: 5px; padding: 2px 5px; flex: none; }
  .empty { padding: 40px; text-align: center; color: var(--muted); }
</style>
