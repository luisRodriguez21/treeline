<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { api, type PullMode } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";

  let { query = $bindable("") }: { query?: string } = $props();

  let menu = $state<null | "pull" | "push" | "branch" | "stash" | "switch">(null);
  let pullMode = $state<PullMode>("merge");
  let newBranch = $state("");
  let stashMsg = $state("");
  let stashUntracked = $state(true);

  const st = $derived(app.status);
  const remotes = $derived(app.branches.remotes);
  const dirty = $derived(st ? st.staged.length + st.unstaged.length + st.untracked.length > 0 : false);

  $effect(() => {
    const close = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest(".menuwrap")) menu = null;
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  });

  const toggle = (m: typeof menu) => (menu = menu === m ? null : m);

  function pull(remote?: string) {
    menu = null;
    app.run("Pulling", (r) => api.pull(r, pullMode, remote ?? null), "Pulled");
  }
  function push(remote?: string) {
    menu = null;
    app.run("Pushing", (r) => api.push(r, remote ?? null), remote ? `Pushed to ${remote}` : "Pushed");
  }
  async function createBranch() {
    const name = newBranch.trim();
    if (!name) return;
    menu = null;
    await app.run(null, (r) => invoke("create_branch", { repo: r, name }), `Created and switched to ${name}`);
    newBranch = "";
  }
  async function stash() {
    menu = null;
    await app.run(null, (r) => api.stashPush(r, stashMsg, stashUntracked), "Changes stashed");
    stashMsg = "";
  }
  const pop = () => app.run(null, (r) => api.stashPop(r, 0), "Latest stash applied and removed");
  const checkout = (name: string) => {
    menu = null;
    app.run(null, (r) => api.checkout(r, name), `Switched to ${name}`);
  };
  const terminal = () => app.run(null, (r) => invoke("open_terminal", { repo: r }));
</script>

<header class="bar">
  <div class="tabs" data-tauri-drag-region>
    {#each app.tabs as t, i (t.path)}
      <div class="tab" class:on={i === app.active} title={t.path}>
        <button class="tabbtn" onclick={() => app.activate(i)}>
          <span class="dot"></span>{t.name}
        </button>
        <button class="x" aria-label={`Close ${t.name}`} onclick={() => app.closeTab(i)}><Icon name="close" size={12} /></button>
      </div>
    {/each}
    <button class="newtab" class:on={app.active === -1} aria-label="New tab" onclick={() => app.showHome()}><Icon name="plus" size={15} /></button>
    <div class="drag" data-tauri-drag-region></div>
  </div>

  {#if app.repo}
    <div class="actions" data-tauri-drag-region>
      <div class="crumb">
        <span class="lbl">REPOSITORY</span>
        <button class="ghost big" onclick={() => app.showHome()}>{app.repo.name}</button>
      </div>
      <span class="sep">›</span>
      <div class="crumb menuwrap">
        <span class="lbl">BRANCH</span>
        <button class="ghost big branch" onclick={() => toggle("switch")}>{st?.branch ?? "detached"} ▾</button>
        {#if menu === "switch"}
          <div class="menu">
            <div class="mh">Switch branch</div>
            {#each app.branches.local as b (b.name)}
              <button onclick={() => checkout(b.name)} disabled={b.is_head}>{b.is_head ? "✓ " : ""}{b.name}</button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="tools">
        <button class="tool" onclick={() => app.fetchAll()} disabled={!!app.busy} title="Fetch all remotes">
          <Icon name="fetch" size={18} />Fetch
        </button>
        <div class="menuwrap split">
          <button class="tool" onclick={() => pull()} disabled={!!app.busy} title="Pull from upstream">
            <Icon name="pull" size={18} />Pull{#if st?.behind}<span class="badge blue">{st.behind}</span>{/if}
          </button>
          <button class="caret" aria-label="Pull options" onclick={() => toggle("pull")} disabled={!!app.busy}>▾</button>
          {#if menu === "pull"}
            <div class="menu">
              <div class="mh">Integrate with</div>
              <label><input type="radio" bind:group={pullMode} value="merge" /> Merge</label>
              <label><input type="radio" bind:group={pullMode} value="rebase" /> Rebase</label>
              <label><input type="radio" bind:group={pullMode} value="ff-only" /> Fast-forward only</label>
              <div class="mh">Pull from</div>
              <button onclick={() => pull()}>Upstream {st?.upstream ? `(${st.upstream})` : ""}</button>
              {#each remotes as r (r.name)}<button onclick={() => pull(r.name)}>{r.name}/{st?.branch}</button>{/each}
            </div>
          {/if}
        </div>
        <div class="menuwrap split">
          <button class="tool" onclick={() => push()} disabled={!!app.busy} title="Push current branch">
            <Icon name="push" size={18} />Push{#if st?.ahead}<span class="badge green">{st.ahead}</span>{/if}
          </button>
          <button class="caret" aria-label="Push options" onclick={() => toggle("push")} disabled={!!app.busy}>▾</button>
          {#if menu === "push"}
            <div class="menu">
              <div class="mh">Push {st?.branch} to</div>
              {#each remotes as r (r.name)}<button onclick={() => push(r.name)}>{r.name} <small>{r.push_url}</small></button>{/each}
              {#if !remotes.length}<div class="mh">No remotes</div>{/if}
            </div>
          {/if}
        </div>
        <div class="menuwrap">
          <button class="tool" onclick={() => toggle("branch")} title="New branch from here"><Icon name="branch" size={18} />Branch</button>
          {#if menu === "branch"}
            <div class="menu form">
              <!-- svelte-ignore a11y_autofocus -->
              <input autofocus placeholder="new-branch-name" bind:value={newBranch} onkeydown={(e) => e.key === "Enter" && createBranch()} />
              <button class="primary" onclick={createBranch} disabled={!newBranch.trim()}>Create and switch</button>
            </div>
          {/if}
        </div>
        <div class="menuwrap">
          <button class="tool" onclick={() => toggle("stash")} disabled={!dirty} title="Stash your changes"><Icon name="stash" size={18} />Stash</button>
          {#if menu === "stash"}
            <div class="menu form">
              <!-- svelte-ignore a11y_autofocus -->
              <input autofocus placeholder="Message (optional)" bind:value={stashMsg} onkeydown={(e) => e.key === "Enter" && stash()} />
              <label><input type="checkbox" bind:checked={stashUntracked} /> Include new files</label>
              <button class="primary" onclick={stash}>Stash changes</button>
            </div>
          {/if}
        </div>
        <button class="tool" onclick={pop} disabled={!app.stashes.length} title="Apply and remove the latest stash">
          <Icon name="pop" size={18} />Pop{#if app.stashes.length}<span class="badge amber">{app.stashes.length}</span>{/if}
        </button>
        <button class="tool" onclick={terminal} title="Open Terminal here"><Icon name="terminal" size={18} />Terminal</button>
      </div>

      <label class="search">
        <Icon name="search" size={15} />
        <input placeholder="Search commits, authors, SHA…" bind:value={query} aria-label="Search commits" />
      </label>
    </div>
    {#if app.busy}
      <div class="progress"><span class="spin"></span>{app.busy}… <span class="pl">{app.progress}</span></div>
    {/if}
  {/if}
</header>

<style>
  .bar { flex: none; position: relative; }
  .tabs { height: 38px; display: flex; align-items: stretch; background: var(--bg-deep); border-bottom: 1px solid var(--border); padding-left: 78px; }
  .tab { display: flex; align-items: center; border-right: 1px solid var(--border); color: var(--muted); }
  .tab.on { background: var(--panel); color: var(--fg); }
  .tabbtn { background: none; border: 0; border-radius: 0; color: inherit; padding: 0 6px 0 16px; height: 100%; font-weight: 500; }
  .tab.on .tabbtn { font-weight: 600; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: #3a4150; }
  .tab.on .dot { background: #5b9dff; }
  .x { background: none; border: 0; color: var(--dim); padding: 4px 10px 4px 4px; opacity: 0; }
  .tab:hover .x { opacity: 1; }
  .newtab { background: none; border: 0; border-radius: 0; color: var(--muted); padding: 0 12px; }
  .newtab.on { background: var(--panel); color: var(--fg); }
  .drag { flex: 1; }
  .actions { height: 60px; display: flex; align-items: center; gap: 6px; padding: 0 14px; background: var(--panel); border-bottom: 1px solid var(--border); }
  .crumb { display: flex; flex-direction: column; line-height: 1.1; }
  .lbl { font-size: 10px; color: var(--muted); letter-spacing: .05em; padding-left: 4px; }
  .big { font-weight: 700; font-size: 15px; padding: 2px 4px; }
  .branch { color: #9cc3ff; font-weight: 600; }
  .sep { color: #4a5262; font-size: 18px; margin: 0 2px; }
  .tools { display: flex; gap: 2px; margin-left: 20px; }
  .tool { flex-direction: column; gap: 3px; min-width: 58px; height: 50px; justify-content: center; background: transparent; border-color: transparent; font-size: 11px; position: relative; }
  .tool:hover:not(:disabled) { background: var(--hover); filter: none; }
  .split { display: flex; align-items: center; }
  .caret { background: transparent; border: 0; color: var(--muted); padding: 4px 2px; margin-left: -6px; font-size: 10px; }
  .badge { position: absolute; top: 3px; right: 6px; min-width: 16px; height: 16px; border-radius: 8px; color: #0e1014; font: 700 10px var(--sans); display: grid; place-items: center; padding: 0 4px; }
  .badge.blue { background: #5b9dff; } .badge.green { background: var(--green); } .badge.amber { background: var(--amber); }
  .menuwrap { position: relative; }
  .menu { position: absolute; top: calc(100% + 6px); left: 0; min-width: 240px; max-width: 420px; max-height: 70vh; overflow: auto; background: var(--raised); border: 1px solid var(--border-2); border-radius: 9px; padding: 6px; box-shadow: 0 12px 32px #000a; z-index: 40; display: flex; flex-direction: column; gap: 2px; }
  .menu > button { background: none; border: 0; text-align: left; padding: 6px 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: block; }
  .menu > button:hover:not(:disabled) { background: var(--hover); }
  .menu small { color: var(--dim); margin-left: 6px; font-size: 11px; }
  .menu label { display: flex; gap: 6px; align-items: center; padding: 4px 8px; }
  .menu.form { padding: 10px; gap: 8px; }
  .mh { color: var(--muted); font-size: 11px; text-transform: uppercase; letter-spacing: .05em; padding: 6px 8px 2px; }
  .search { margin-left: auto; display: flex; align-items: center; gap: 8px; height: 34px; width: 280px; padding: 0 10px; border: 1px solid var(--border-2); border-radius: 8px; background: var(--input); color: var(--dim); }
  .search input { border: 0; background: none; padding: 0; flex: 1; outline: none; }
  .progress { position: absolute; right: 14px; bottom: -28px; z-index: 30; display: flex; align-items: center; gap: 8px; font-size: 12px; background: var(--raised); border: 1px solid var(--border-2); border-radius: 7px; padding: 4px 10px; max-width: 460px; }
  .pl { font: 11px var(--mono); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .spin { width: 11px; height: 11px; border: 2px solid var(--border-2); border-top-color: #5b9dff; border-radius: 50%; animation: s .8s linear infinite; flex: none; }
  @keyframes s { to { transform: rotate(360deg); } }
</style>
