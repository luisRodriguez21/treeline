<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api, type Identity } from "./api";
  import Icon from "./Icon.svelte";
  import { app } from "./store.svelte";
  import { errText, splitPath } from "./util";

  let globalId = $state<Identity | null>(null);
  onMount(async () => {
    globalId = await api.identity("/").catch(() => null);
  });
  $effect(() => {
    if (app.modal === null) api.identity("/").then((i) => (globalId = i)).catch(() => {});
  });

  async function openFolder() {
    const d = await open({ directory: true, title: "Open a Git repository" });
    if (typeof d === "string") await app.open(d);
  }

  async function createRepo() {
    const d = await open({ directory: true, title: "Choose a folder for the new repository" });
    if (typeof d !== "string") return;
    try {
      const info = await api.initRepo(d);
      app.toast("ok", `Created a new repository in ${info.name}`);
      await app.open(info.path);
    } catch (e) {
      app.toast("error", errText(e));
    }
  }

  async function forget(p: string) {
    app.settings = await api.removeRecent(p);
  }

  const providerName = (k: string, host: string) =>
    k === "github" ? "GitHub" : host === "gitlab.com" ? "GitLab" : "GitLab self-managed";
</script>

<div class="home">
  <div class="inner">
    <div class="brand">
      <img src="/app-icon.png" alt="" width="44" height="44" />
      <div>
        <h1>Treeline</h1>
        <p>Open a repository, clone one from GitHub or GitLab, or start a new one.</p>
      </div>
    </div>

    <div class="actions">
      <button class="card" onclick={openFolder}><Icon name="folder" size={20} /><b>Open</b><span>A folder on this Mac</span></button>
      <button class="card" onclick={() => (app.modal = "clone")}><Icon name="download" size={20} /><b>Clone</b><span>From GitHub, GitLab or a URL</span></button>
      <button class="card" onclick={createRepo}><Icon name="plus" size={20} /><b>Create</b><span>git init in a folder</span></button>
    </div>

    <div class="cols">
      <section>
        <h2>RECENT</h2>
        {#each app.settings.recent_repos as p (p)}
          {@const parts = splitPath(p)}
          <div class="recent">
            <button class="ghost open" onclick={() => app.open(p)}>
              <Icon name="tree" size={15} />
              <span class="rn">{parts.file}</span>
              <span class="rp">{p}</span>
            </button>
            <button class="ghost x" title="Remove from recent" onclick={() => forget(p)}><Icon name="close" size={12} /></button>
          </div>
        {:else}
          <p class="empty">Repositories you open show up here.</p>
        {/each}
      </section>

      <section>
        <h2>CONNECTED ACCOUNTS</h2>
        {#each app.settings.accounts as a (a.id)}
          <div class="acc">
            <span class="prov {a.kind}">{#if a.kind === "gitlab"}<Icon name="gitlab" size={14} />{:else}GH{/if}</span>
            <div class="who">
              <b>{a.username}</b>
              <span>{providerName(a.kind, a.host)} · {a.host}{a.emails.length ? ` · ${a.emails.join(", ")}` : ""}</span>
            </div>
            <span class="okdot">Connected</span>
          </div>
        {:else}
          <p class="empty">No accounts yet. SSH keys and Keychain logins you already use keep working.</p>
        {/each}
        <div class="connect">
          <button onclick={() => { app.accountKind = "github"; app.modal = "accounts"; }}><span class="prov">GH</span> Connect GitHub</button>
          <button onclick={() => { app.accountKind = "gitlab"; app.modal = "accounts"; }}><span class="prov gitlab"><Icon name="gitlab" size={13} /></span> Connect GitLab</button>
        </div>

        <h2 class="mt">COMMIT IDENTITY</h2>
        <div class="ident">
          <span>Global:</span>
          <b>{globalId?.name || "not set"}</b>
          {#if globalId?.email}<span class="mail">&lt;{globalId.email}&gt;</span>{/if}
          <button class="ghost small" onclick={() => (app.modal = "identity")}>Edit</button>
        </div>
        <p class="note">You can override it per repo. If the email is not verified on a connected account, you get a warning before committing so it never shows up as an unknown user.</p>
      </section>
    </div>
  </div>
</div>

<style>
  .home { flex: 1; overflow: auto; background: var(--bg); }
  .inner { max-width: 980px; margin: 0 auto; padding: 44px 32px; }
  .brand { display: flex; gap: 14px; align-items: center; margin-bottom: 28px; }
  .brand img { border-radius: 10px; }
  h1 { margin: 0; font-size: 22px; }
  .brand p { margin: 2px 0 0; color: var(--muted); }
  .actions { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; margin-bottom: 30px; }
  .card { flex-direction: column; align-items: flex-start; gap: 6px; padding: 16px; background: var(--panel); border-color: var(--border); color: var(--blue); }
  .card b { color: var(--fg); font-size: 14px; }
  .card span { color: var(--muted); font-weight: 400; font-size: 12px; }
  .cols { display: grid; grid-template-columns: 1.3fr 1fr; gap: 28px; }
  h2 { font-size: 11px; letter-spacing: .08em; color: var(--dim); margin: 0 0 10px; }
  h2.mt { margin-top: 26px; }
  .recent { display: flex; align-items: center; border-radius: 8px; }
  .recent:hover { background: var(--hover); }
  .open { flex: 1; min-width: 0; justify-content: flex-start; padding: 8px 10px; color: var(--blue); }
  .rn { color: var(--fg); font-weight: 600; flex: none; }
  .rp { color: var(--dim); font: 11px var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { color: var(--dim); opacity: 0; }
  .recent:hover .x { opacity: 1; }
  .empty, .note { color: var(--muted); font-size: 12px; line-height: 1.5; }
  .acc { display: flex; gap: 10px; align-items: center; padding: 8px 10px; background: var(--panel); border: 1px solid var(--border); border-radius: 8px; margin-bottom: 6px; }
  .prov { width: 26px; height: 26px; border-radius: 6px; display: grid; place-items: center; font: 700 10px var(--mono); background: #232a36; flex: none; }
  .prov.gitlab { color: #fc6d26; }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .who span { color: var(--muted); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .okdot { color: var(--green); font-size: 11px; }
  .connect { display: flex; gap: 8px; margin-top: 4px; }
  .connect button { font-size: 12px; padding: 4px 10px 4px 5px; }
  .connect .prov { width: 22px; height: 22px; }
  .ident { display: flex; gap: 6px; align-items: baseline; flex-wrap: wrap; }
  .ident span { color: var(--muted); }
  .mail { font-family: var(--mono); font-size: 12px; }
  .small { font-size: 12px; color: var(--blue); padding: 2px 6px; }
</style>
