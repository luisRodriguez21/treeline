<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./api";
  import Modal from "./Modal.svelte";
  import { app } from "./store.svelte";
  import { errText } from "./util";

  // Without an open repo only the global identity can be edited.
  const repo = app.active >= 0 ? app.repo?.path ?? null : null;
  let local = $state(false);
  let name = $state("");
  let email = $state("");
  let saving = $state(false);

  const verified = $derived(app.settings.accounts.flatMap((a) => a.emails));

  onMount(async () => {
    const id = await api.identity(repo ?? "/").catch(() => null);
    if (id) { name = id.name; email = id.email; local = !!repo && id.local; }
  });

  async function save() {
    saving = true;
    try {
      await api.setIdentity(repo ?? "/", name.trim(), email.trim(), local);
      app.toast("ok", local ? "Identity saved for this repository" : "Global identity saved");
      if (repo) await app.refresh();
      app.modal = null;
    } catch (e) {
      app.toast("error", errText(e));
    } finally {
      saving = false;
    }
  }
</script>

<Modal title="Commit identity" width={500} onclose={() => (app.modal = null)}>
  <div class="body">
    {#if repo}
      <div class="seg">
        <button class:on={!local} onclick={() => (local = false)}>Global (all repos)</button>
        <button class:on={local} onclick={() => (local = true)}>Only {app.repo?.name}</button>
      </div>
    {/if}
    <label>Name <input bind:value={name} placeholder="Your Name" /></label>
    <label>Email
      <input bind:value={email} placeholder="you@example.com" list="verified-emails" />
      <datalist id="verified-emails">{#each verified as e}<option value={e}></option>{/each}</datalist>
    </label>
    {#if verified.length}
      <div class="chips">
        {#each verified as e}<button class="chip" class:on={e === email} onclick={() => (email = e)}>{e} ✓</button>{/each}
      </div>
    {/if}
    {#if email && verified.length && !verified.includes(email.trim())}
      <p class="warn">This email is not verified on any connected account. Commits won't link to your profile.</p>
    {/if}
    <p class="note">Written with <code>git config {local ? "--local" : "--global"}</code>. Nothing else changes.</p>
    <div class="foot">
      <button onclick={() => (app.modal = null)}>Cancel</button>
      <button class="primary" disabled={!name.trim() || !email.trim() || saving} onclick={save}>Save</button>
    </div>
  </div>
</Modal>

<style>
  .body { padding: 18px; display: flex; flex-direction: column; gap: 12px; }
  label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--muted); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { font-size: 11px; padding: 3px 8px; color: var(--green); }
  .chip.on { border-color: var(--primary); }
  .warn { margin: 0; color: var(--amber); font-size: 12px; }
  .note { margin: 0; color: var(--dim); font-size: 11px; }
  code { font-family: var(--mono); }
  .foot { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
</style>
