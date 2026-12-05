<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ask } from "@tauri-apps/plugin-dialog";
  import { api, type ProviderKind } from "./api";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import { app } from "./store.svelte";
  import { errText } from "./util";

  let kind = $state<ProviderKind>(app.accountKind);
  let selfManaged = $state(false);
  let host_ = $state("");
  let token = $state("");
  let saving = $state(false);

  const host = $derived(kind === "gitlab" && selfManaged ? host_.trim().replace(/^https?:\/\//, "").replace(/\/.*$/, "") : kind === "gitlab" ? "gitlab.com" : "github.com");
  const help = $derived(
    kind === "github"
      ? {
          steps: "GitHub → Settings → Developer settings → Personal access tokens → Tokens (classic) → Generate new token (classic).",
          scopes: "repo, read:user, user:email",
          url: "https://github.com/settings/tokens/new?scopes=repo,read:user,user:email&description=Treeline",
        }
      : {
          steps: "GitLab → Preferences (your avatar) → Access tokens → Add new token.",
          scopes: "read_user, read_api, read_repository, write_repository",
          url: `https://${host}/-/user_settings/personal_access_tokens?name=Treeline&scopes=read_user,read_api,read_repository,write_repository`,
        },
  );


  async function connect() {
    saving = true;
    try {
      app.settings = await api.addAccount(kind, kind === "gitlab" && selfManaged ? host_.trim() : "", token.trim());
      const acc = app.settings.accounts[app.settings.accounts.length - 1];
      token = "";
      app.toast("ok", `Connected ${acc?.username} on ${acc?.host}`);
    } catch (e) {
      app.toast("error", errText(e));
    } finally {
      saving = false;
    }
  }

  async function remove(id: string, label: string) {
    
    if (!(await ask(`Disconnect ${label}? Its token is deleted from the macOS Keychain.`, { title: "Disconnect account", kind: "warning" }))) return;
    app.settings = await api.removeAccount(id);
  }
</script>

<Modal title="Connect GitHub and GitLab" width={640} locked={saving} onclose={() => (app.modal = null)}>
  <div class="body">
    <p class="lead">Used to list your repos, clone private ones, fetch and push over HTTPS, and pick a verified commit email. Your SSH keys and existing Keychain logins keep working and are tried first.</p>

    {#if app.settings.accounts.length}
      <div class="list">
        {#each app.settings.accounts as a (a.id)}
          <div class="acc">
            <span class="prov {a.kind}">{#if a.kind === "gitlab"}<Icon name="gitlab" size={14} />{:else}GH{/if}</span>
            <div class="who"><b>{a.username}</b><span>{a.host}{a.emails.length ? ` · ${a.emails.map((e) => e + " ✓").join(" · ")}` : ""}</span></div>
            <button class="danger small" onclick={() => remove(a.id, `${a.username} (${a.host})`)}>Disconnect</button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="form">
      <div class="row">
        <div class="seg">
          <button class:on={kind === "github"} onclick={() => (kind = "github")}>GitHub.com</button>
          <button class:on={kind === "gitlab"} onclick={() => (kind = "gitlab")}>GitLab</button>
        </div>
        {#if kind === "gitlab"}
          <div class="seg">
            <button class:on={!selfManaged} onclick={() => (selfManaged = false)}>gitlab.com</button>
            <button class:on={selfManaged} onclick={() => (selfManaged = true)}>Self-managed</button>
          </div>
        {/if}
      </div>
      {#if kind === "gitlab" && selfManaged}
        <label>Server <input bind:value={host_} placeholder="gitlab.yourcompany.com" /></label>
      {/if}
      <label>Personal access token
        <input type="password" bind:value={token} placeholder={kind === "github" ? "ghp_… or github_pat_…" : "glpat-…"} autocomplete="off" />
      </label>
      <div class="steps">
        <button class="small" disabled={kind === "gitlab" && selfManaged && !host_.trim()} onclick={() => invoke("open_url", { url: help.url }).catch((e) => app.toast("error", errText(e)))}>Create token on {host} ↗</button>
        <p class="help">Opens the page with the right permissions already ticked. Generate it, copy it and paste it above.<br>Manual path: {help.steps} Scopes: <code>{help.scopes}</code>.</p>
      </div>
      <button class="primary" disabled={!token.trim() || (kind === "gitlab" && selfManaged && !host_.trim()) || saving} onclick={connect}>
        {saving ? "Verifying…" : "Connect account"}
      </button>
    </div>

    <div class="info">
      <Icon name="lock" size={14} />
      <p><b>Where tokens live.</b> Only in the macOS Keychain. Never in files, logs, or remote URLs. Git gets them through a one-off credential helper, after your own SSH keys and Keychain logins.</p>
    </div>
    <p class="note">Heroku needs no account here: it's just another git remote and uses what <code>heroku login</code> saved. One-click OAuth sign-in is on the roadmap.</p>
  </div>
</Modal>

<style>
  .body { padding: 18px; display: flex; flex-direction: column; gap: 14px; overflow: auto; }
  .lead { margin: 0; color: var(--muted); line-height: 1.5; }
  .list { display: flex; flex-direction: column; gap: 6px; }
  .acc { display: flex; gap: 10px; align-items: center; padding: 8px 10px; background: var(--side); border: 1px solid var(--border); border-radius: 8px; }
  .prov { width: 26px; height: 26px; border-radius: 6px; display: grid; place-items: center; font: 700 10px var(--mono); background: #232a36; flex: none; }
  .prov.gitlab { color: #fc6d26; }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .who span { color: var(--muted); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 11px; padding: 3px 8px; }
  .form { display: flex; flex-direction: column; gap: 12px; padding: 14px; border: 1px solid var(--border); border-radius: 10px; background: var(--side); }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--muted); }
  .steps { display: flex; flex-direction: column; gap: 6px; align-items: flex-start; }
  .help { margin: 0; font-size: 11px; color: var(--muted); line-height: 1.5; }
  code { font-family: var(--mono); font-size: 11px; color: var(--fg-2); }
  .info { display: flex; gap: 10px; color: var(--green); align-items: flex-start; }
  .info p { margin: 0; color: var(--muted); font-size: 12px; line-height: 1.5; }
  .info b { color: var(--fg-2); }
  .note { margin: 0; color: var(--dim); font-size: 11px; }
</style>
