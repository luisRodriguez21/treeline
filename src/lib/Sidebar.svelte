<script lang="ts">
  import { api } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { timeAgo } from "./util";

  let filter = $state("");
  let open = $state({ local: true, remotes: true, stashes: true });
  let collapsed = $state<Record<string, boolean>>({});

  const q = $derived(filter.trim().toLowerCase());
  const match = (n: string) => !q || n.toLowerCase().includes(q);
  const failing = $derived(Object.values(app.remoteState).filter((s) => !s.ok).length);

  function selectSha(sha: string) {
    const full = app.graph.find((c) => c.sha.startsWith(sha));
    if (full) { app.selection = { kind: "commit", sha: full.sha }; app.diff = null; }
  }
  const checkout = (name: string) => app.run(null, (r) => api.checkout(r, name), `Switched to ${name}`);
  const checkoutRemote = (full: string, name: string) =>
    app.run(null, (r) => api.checkoutRemote(r, full, name), `Local branch ${name} ready`);
</script>

<nav class="side" aria-label="Branches, remotes and stashes">
  <input class="filter" placeholder="Filter branches" aria-label="Filter branches" bind:value={filter} />

  <button class="sec" onclick={() => (open.local = !open.local)}>
    <Icon name={open.local ? "down" : "chevron"} size={12} />LOCAL<span class="n">{app.branches.local.length}</span>
  </button>
  {#if open.local}
    {#each app.branches.local.filter((b) => match(b.name)) as b (b.name)}
      <button class="item" class:head={b.is_head} onclick={() => selectSha(b.sha)} ondblclick={() => !b.is_head && checkout(b.name)}
        title={`${b.subject}\n${b.upstream ? "Tracks " + b.upstream : "No upstream"} · double-click to switch`}>
        <span class="ck">{#if b.is_head}<Icon name="check" size={13} />{/if}</span>
        <span class="name">{b.name}</span>
        {#if b.gone}<span class="gone">gone</span>{/if}
        {#if b.behind}<span class="behind">↓{b.behind}</span>{/if}
        {#if b.ahead}<span class="ahead">↑{b.ahead}</span>{/if}
      </button>
    {/each}
  {/if}

  <button class="sec" onclick={() => (open.remotes = !open.remotes)}>
    <Icon name={open.remotes ? "down" : "chevron"} size={12} />REMOTES
    {#if failing}<span class="fail"><Icon name="warn" size={11} /> {failing} failing</span>{/if}
    <span class="n">{app.branches.remotes.length}</span>
  </button>
  {#if open.remotes}
    {#if !app.branches.remotes.length}<div class="hint">No remotes yet. Add one with <code>git remote add</code> and it shows up here.</div>{/if}
    {#each app.branches.remotes as rm (rm.name)}
      {@const s = app.remoteState[rm.name]}
      <button class="rhead" onclick={() => (collapsed[rm.name] = !collapsed[rm.name])} title={rm.fetch_url}>
        <Icon name={collapsed[rm.name] ? "chevron" : "down"} size={12} />
        <Icon name={rm.provider === "gitlab" ? "gitlab" : "cloud"} size={14} />
        <span class="rname">{rm.name}</span>
        {#if s && !s.ok}<span class="err">failed</span>{:else if s}<span class="okk">✓</span>{/if}
        <span class="n">{rm.branches.length}</span>
      </button>
      {#if !collapsed[rm.name]}
        {#if s && !s.ok}<div class="errmsg">{s.error}</div>{/if}
        {#if !rm.branches.length && !(s && !s.ok)}<div class="hint sub">Branches appear after the first fetch.</div>{/if}
        {#each rm.branches.filter((b) => match(b.full_name)) as b (b.full_name)}
          <button class="item sub" onclick={() => selectSha(b.sha)} ondblclick={() => checkoutRemote(b.full_name, b.name)}
            title={`${b.subject} · ${timeAgo(b.time)}\nDouble-click to check out as a local branch`}>
            <span class="name">{b.name}</span><span class="when">{timeAgo(b.time)}</span>
          </button>
        {/each}
      {/if}
    {/each}
  {/if}

  <button class="sec" onclick={() => (open.stashes = !open.stashes)}>
    <Icon name={open.stashes ? "down" : "chevron"} size={12} />STASHES<span class="n">{app.stashes.length}</span>
  </button>
  {#if open.stashes}
    {#if !app.stashes.length}<div class="hint">No stashes</div>{/if}
    {#each app.stashes as s (s.sha)}
      <button class="item" class:sel={app.selection.kind === "stash" && app.selection.index === s.index}
        onclick={() => { app.selection = { kind: "stash", index: s.index }; app.diff = null; }} title={s.message}>
        <span class="box"></span><span class="name">{s.message}</span>
        {#if /auto ?stash/i.test(s.message)}<span class="auto">auto</span>{/if}
      </button>
    {/each}
  {/if}
</nav>

<style>
  .side { width: 264px; flex: none; overflow: auto; background: var(--side); border-right: 1px solid var(--border-2); padding: 10px 0 24px; }
  .filter { margin: 0 12px 6px; width: calc(100% - 24px); font-size: 12px; }
  .sec { display: flex; align-items: center; gap: 6px; width: 100%; background: none; border: 0; border-radius: 0; color: var(--muted); font: 600 11px var(--sans); letter-spacing: .06em; padding: 12px 14px 5px; }
  .n { margin-left: auto; color: var(--blue); font-weight: 600; letter-spacing: 0; }
  .fail { display: inline-flex; align-items: center; gap: 3px; padding: 0 5px; border-radius: 4px; background: #3a1616; color: var(--red); font-size: 10px; letter-spacing: 0; }
  .item { display: flex; align-items: center; gap: 7px; width: 100%; height: 28px; background: none; border: 0; border-radius: 0; padding: 0 14px 0 16px; color: var(--fg-2); font-weight: 400; text-align: left; }
  .item:hover { background: var(--hover); filter: none; }
  .item.head { background: var(--sel); color: var(--fg); font-weight: 700; }
  .item.sel { background: var(--sel); }
  .item.sub { padding-left: 40px; }
  .ck { width: 14px; color: var(--green); display: grid; place-items: center; }
  .name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ahead { color: var(--green); font: 500 11px var(--mono); }
  .behind { color: var(--blue); font: 500 11px var(--mono); }
  .gone { color: var(--red); font-size: 10px; }
  .when { color: var(--dim); font-size: 11px; white-space: nowrap; }
  .rhead { display: flex; align-items: center; gap: 7px; width: 100%; height: 30px; background: none; border: 0; border-radius: 0; padding: 0 14px; color: var(--fg); }
  .rhead:hover { background: var(--hover); filter: none; }
  .rname { font-weight: 600; }
  .okk { color: #8be3a6; font-size: 11px; }
  .err { color: var(--red); font-size: 11px; }
  .errmsg { margin: 0 14px 4px 40px; font-size: 11px; color: var(--red); line-height: 1.4; }
  .hint { padding: 3px 16px; color: var(--dim); font-size: 12px; line-height: 1.4; }
  .hint.sub { padding-left: 40px; }
  .box { width: 10px; height: 10px; border: 1.5px dashed var(--muted); border-radius: 3px; flex: none; }
  .auto { font-size: 10px; color: var(--amber); }
  code { font-family: var(--mono); font-size: 11px; }
</style>
