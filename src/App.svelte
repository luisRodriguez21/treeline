<script lang="ts">
  import { onMount } from "svelte";
  import AccountsDialog from "./lib/AccountsDialog.svelte";
  import ChangesPanel from "./lib/ChangesPanel.svelte";
  import CloneDialog from "./lib/CloneDialog.svelte";
  import CommitPanel from "./lib/CommitPanel.svelte";
  import DiffView from "./lib/DiffView.svelte";
  import Graph from "./lib/Graph.svelte";
  import MergeView from "./lib/MergeView.svelte";
  import Home from "./lib/Home.svelte";
  import IdentityDialog from "./lib/IdentityDialog.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import Toolbar from "./lib/Toolbar.svelte";
  import { app } from "./lib/store.svelte";
  import { timeAgo } from "./lib/util";

  let query = $state("");
  let now = $state(Date.now());

  onMount(() => {
    app.init();
    const t = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(t);
  });

  const remotes = $derived(app.branches.remotes);

  function onKey(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey)) return;
    if (e.key === "r" && app.repo) { e.preventDefault(); app.refresh(); }
    else if (e.key === "t") { e.preventDefault(); app.showHome(); }
    else if (/^[1-9]$/.test(e.key) && app.tabs[Number(e.key) - 1]) { e.preventDefault(); app.activate(Number(e.key) - 1); }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="shell">
  <Toolbar bind:query />

  {#if app.repo}
    <div class="main">
      <Sidebar />
      <div class="center">
        {#if app.diff?.source === "conflict"}<MergeView />{:else if app.diff}<DiffView />{:else}<Graph {query} />{/if}
      </div>
      {#if app.selection.kind === "wip"}<ChangesPanel />{:else}<CommitPanel />{/if}
    </div>
    <footer>
      <span>{now && app.lastFetch ? `Fetched ${timeAgo(app.lastFetch / 1000)}` : "Not fetched yet"} · auto-fetch every 5 min</span>
      <div class="remotes">
        {#each remotes as r (r.name)}
          {@const s = app.remoteState[r.name]}
          <span class="rs" title={s?.error ?? r.fetch_url}>
            <i class:ok={s?.ok} class:bad={s && !s.ok}></i>{r.name}
          </span>
        {/each}
      </div>
      {#if app.identity}<button class="ghost who" onclick={() => (app.modal = "identity")}>{app.identity.name || "No name"} &lt;{app.identity.email || "no email"}&gt;{app.identity.local ? " · this repo" : ""}</button>{/if}
    </footer>
  {:else}
    <Home />
  {/if}
</div>

{#if app.modal === "clone"}<CloneDialog />{/if}
{#if app.modal === "accounts"}<AccountsDialog />{/if}
{#if app.modal === "identity"}<IdentityDialog />{/if}

<div class="toasts">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">{t.text}</div>
  {/each}
</div>

<style>
  .shell { height: 100vh; display: flex; flex-direction: column; }
  .main { flex: 1; min-height: 0; display: flex; overflow: hidden; }
  .center { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--bg); overflow: hidden; }
  footer { height: 26px; flex: none; display: flex; align-items: center; gap: 16px; padding: 0 12px; background: var(--bg-deep); border-top: 1px solid var(--border); color: var(--dim); font-size: 11px; }
  .remotes { display: flex; gap: 12px; }
  .rs { display: flex; align-items: center; gap: 5px; }
  .rs i { width: 7px; height: 7px; border-radius: 50%; background: #3a4150; }
  .rs i.ok { background: var(--green); }
  .rs i.bad { background: #ff6b6b; }
  .who { margin-left: auto; font-size: 11px; color: var(--dim); padding: 0 4px; }
  .toasts { position: fixed; left: 50%; transform: translateX(-50%); bottom: 40px; align-items: center; display: flex; flex-direction: column; gap: 8px; z-index: 80; max-width: 420px; }
  .toast { padding: 10px 14px; border-radius: 9px; background: var(--raised); border: 1px solid var(--border-2); box-shadow: 0 10px 30px #0009; white-space: pre-wrap; font-size: 12px; }
  .toast.ok { border-color: #2b5a3a; color: #a6f0bf; }
  .toast.error { border-color: #6a2b2b; color: #ffb0b0; }
</style>
