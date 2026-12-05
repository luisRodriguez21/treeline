<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let { title, width = 560, locked = false, onclose, children }: {
    title: string; width?: number; locked?: boolean; onclose: () => void; children: Snippet;
  } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !locked && onclose()} />

<div class="overlay" role="presentation" onclick={(e) => e.target === e.currentTarget && !locked && onclose()}>
  <div class="dialog" role="dialog" aria-label={title} style="width: min({width}px, 94vw)">
    <header>
      <h2>{title}</h2>
      <button class="ghost x" aria-label="Close" disabled={locked} onclick={onclose}><Icon name="close" size={14} /></button>
    </header>
    {@render children()}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; background: #000a; display: grid; place-items: center; z-index: 60; }
  .dialog { max-height: 90vh; background: var(--panel); border: 1px solid var(--border-2); border-radius: 12px; display: flex; flex-direction: column; box-shadow: 0 24px 70px #000c; overflow: hidden; }
  header { display: flex; justify-content: space-between; align-items: center; padding: 14px 18px; border-bottom: 1px solid var(--border); }
  h2 { margin: 0; font-size: 15px; }
  .x { color: var(--muted); padding: 4px; }
</style>
