<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type ProviderRepo } from "./api";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import { app } from "./store.svelte";
  import { errText, timeAgo } from "./util";

  // Source: a connected account id, or "url" for a plain URL.
  let source = $state<string>(app.settings.accounts[0]?.id ?? "url");
  let repos = $state<ProviderRepo[]>([]);
  let loading = $state(false);
  let search = $state("");
  let ssh = $state(false);
  let picked = $state<ProviderRepo | null>(null);
  let url = $state("");
  let parent = $state(app.settings.clone_dir ?? "");
  let name = $state("");
  let cloning = $state(false);

  const account = $derived(app.settings.accounts.find((a) => a.id === source) ?? null);
  const filtered = $derived(
    repos.filter((r) => !search.trim() || r.full_name.toLowerCase().includes(search.trim().toLowerCase())),
  );

  $effect(() => {
    const id = source;
    repos = [];
    picked = null;
    if (id === "url") return;
    loading = true;
    api.accountRepos(id)
      .then((r) => { if (source === id) repos = r; })
      .catch((e) => app.toast("error", errText(e)))
      .finally(() => (loading = false));
  });

  $effect(() => {
    if (picked) {
      url = ssh ? picked.ssh_url : picked.https_url;
      name = picked.full_name.split("/").pop() ?? "";
    }
  });

  async function browse() {
    const d = await open({ directory: true, title: "Clone into", defaultPath: parent || undefined });
    if (typeof d === "string") parent = d;
  }

  async function clone() {
    cloning = true;
    app.busy = "Cloning";
    app.progress = "";
    try {
      const info = await api.cloneRepo(url.trim(), parent, name.trim());
      app.modal = null;
      app.toast("ok", `Cloned into ${info.path}`);
      await app.open(info.path);
    } catch (e) {
      app.toast("error", errText(e));
    } finally {
      cloning = false;
      app.busy = null;
    }
  }

  const label = (kind: string, host: string) => (kind === "github" ? "GitHub" : host === "gitlab.com" ? "GitLab" : host);
</script>

<Modal title="Clone a repository" width={860} locked={cloning} onclose={() => (app.modal = null)}>
  <div class="wrap">
    <nav>
      {#each app.settings.accounts as a (a.id)}
        <button class="src" class:on={source === a.id} onclick={() => (source = a.id)}>
          <span class="prov {a.kind}">{#if a.kind === "gitlab"}<Icon name="gitlab" size={13} />{:else}GH{/if}</span>
          <span class="sl"><b>{label(a.kind, a.host)}</b><small>{a.username}</small></span>
        </button>
      {/each}
      <button class="src" class:on={source === "url"} onclick={() => (source = "url")}>
        <span class="prov"><Icon name="download" size={13} /></span>
        <span class="sl"><b>URL</b><small>Any Git server</small></span>
      </button>
      <div class="grow"></div>
      <button class="ghost add" onclick={() => (app.modal = "accounts")}>+ Connect account</button>
    </nav>

    <section class="main">
      {#if account}
        <div class="acct">
          <span class="avatar sm">{account.username.slice(0, 2).toUpperCase()}</span>
          <div><b>{account.username}</b><small>{account.host} · token in macOS Keychain</small></div>
          <input class="search" placeholder="Filter repositories…" bind:value={search} />
        </div>
        <div class="repos">
          {#if loading}<p class="hint">Loading repositories…</p>{/if}
          {#each filtered as r (r.full_name)}
            <button class="repo" class:on={picked?.full_name === r.full_name} onclick={() => (picked = r)}>
              <span class="rn">{r.full_name}</span>
              <span class="vis" class:priv={r.private}>{r.private ? "Private" : "Public"}</span>
              {#if r.updated_at}<span class="when">{timeAgo(Date.parse(r.updated_at) / 1000)}</span>{/if}
              {#if r.description}<span class="desc">{r.description}</span>{/if}
            </button>
          {/each}
          {#if !loading && !filtered.length}<p class="hint">No repositories match.</p>{/if}
        </div>
      {:else}
        <div class="urlpane">
          <p class="hint">Paste an HTTPS or SSH URL. Your SSH keys and Keychain logins are used; connected accounts are tried as a fallback.</p>
        </div>
      {/if}

      <div class="form">
        <label class="url">URL
          <div class="row">
            <input bind:value={url} placeholder="https://github.com/user/repo.git or git@gitlab.com:user/repo.git" oninput={() => (picked = null)} />
            {#if account}
              <div class="seg">
                <button class:on={!ssh} onclick={() => (ssh = false)}>HTTPS</button>
                <button class:on={ssh} onclick={() => (ssh = true)}>SSH</button>
              </div>
            {/if}
          </div>
        </label>
        <div class="row">
          <label class="grow">Clone into
            <div class="row">
              <input value={parent} readonly placeholder="Choose a folder…" />
              <button onclick={browse}>Browse…</button>
            </div>
          </label>
          <label class="nm">Folder name <input bind:value={name} placeholder="(repo name)" /></label>
        </div>
        {#if cloning}<div class="progress">{app.progress || "Connecting…"}</div>{/if}
        <button class="primary go" disabled={!url.trim() || !parent || cloning} onclick={clone}>
          {cloning ? "Cloning…" : `Clone ${name || picked?.full_name.split("/").pop() || ""}`.trim()}
        </button>
      </div>
    </section>
  </div>
</Modal>

<style>
  .wrap { display: flex; height: min(600px, 80vh); }
  nav { width: 200px; flex: none; border-right: 1px solid var(--border); background: var(--side); padding: 10px; display: flex; flex-direction: column; gap: 4px; }
  .src { background: none; border: 1px solid transparent; justify-content: flex-start; padding: 7px 8px; }
  .src.on { background: var(--sel); border-color: #2b4a7a; }
  .prov { width: 24px; height: 24px; border-radius: 6px; display: grid; place-items: center; font: 700 10px var(--mono); background: #232a36; flex: none; color: var(--fg-2); }
  .prov.gitlab { color: #fc6d26; }
  .sl { display: flex; flex-direction: column; align-items: flex-start; min-width: 0; }
  .sl small { color: var(--muted); font-weight: 400; font-size: 11px; }
  .grow { flex: 1; }
  .add { color: var(--blue); font-size: 12px; justify-content: flex-start; }
  .main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .acct { display: flex; gap: 10px; align-items: center; padding: 12px 16px; border-bottom: 1px solid var(--border); }
  .acct div { display: flex; flex-direction: column; }
  .acct small { color: var(--muted); font-size: 11px; }
  .avatar.sm { width: 28px; height: 28px; border-radius: 50%; background: #2b4a7a; display: grid; place-items: center; font: 700 11px var(--sans); }
  .search { margin-left: auto; width: 220px; }
  .repos { flex: 1; overflow: auto; }
  .urlpane { flex: 1; padding: 16px; }
  .repo { display: flex; flex-wrap: wrap; gap: 3px 10px; align-items: center; width: 100%; background: none; border: 0; border-bottom: 1px solid var(--border); border-radius: 0; padding: 9px 16px; text-align: left; }
  .repo:hover { background: var(--hover); filter: none; }
  .repo.on { background: var(--sel); }
  .rn { font-weight: 600; }
  .vis { font-size: 10px; color: var(--muted); border: 1px solid var(--border-2); border-radius: 4px; padding: 0 5px; }
  .vis.priv { color: var(--amber); border-color: #5a4520; }
  .when { margin-left: auto; color: var(--dim); font-size: 11px; font-weight: 400; }
  .desc { width: 100%; color: var(--muted); font-size: 11px; font-weight: 400; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hint { color: var(--muted); font-size: 12px; padding: 0 16px; line-height: 1.5; }
  .form { border-top: 1px solid var(--border); padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--muted); }
  .row { display: flex; gap: 8px; align-items: flex-end; }
  .row input { flex: 1; min-width: 0; }
  .nm { width: 200px; }
  .progress { font: 11px var(--mono); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .go { padding: 9px; font-size: 14px; }
</style>
