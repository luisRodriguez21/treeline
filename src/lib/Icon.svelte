<script lang="ts">
  // Iconos de trazo (24x24). Los de GitLab y "nube" marcan el tipo de remoto en el grafo.
  let { name, size = 16, title = "" }: { name: string; size?: number; title?: string } = $props();

  const P: Record<string, string> = {
    fetch: "M21 12a9 9 0 1 1-3-6.7M21 4v5h-5",
    pull: "M12 4v12M6 10l6 6 6-6M5 20h14",
    push: "M12 20V8M6 14l6-6 6 6M5 4h14",
    branch: "M6 3v12M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 9a9 9 0 0 1-9 9",
    stash: "M4 13h4l2 3h4l2-3h4M4 13v6h16v-6M12 3v8M8 7l4 4 4-4",
    pop: "M4 13h4l2 3h4l2-3h4M4 13v6h16v-6M12 11V3M8 7l4-4 4 4",
    terminal: "M4 17l6-5-6-5M12 19h8",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
    check: "M5 12l5 5 9-10",
    laptop: "M4 6h16v10H4zM2 19h20",
    cloud: "M7 18h10a4 4 0 0 0 .5-7.97A6 6 0 0 0 6 9.5 4.25 4.25 0 0 0 7 18z",
    folder: "M3 7h6l2 2h10v10H3z",
    download: "M12 4v11M7 10l5 5 5-5M5 20h14",
    plus: "M12 5v14M5 12h14",
    close: "M6 6l12 12M18 6L6 18",
    up: "M6 15l6-6 6 6",
    down: "M6 9l6 6 6-6",
    chevron: "M9 6l6 6-6 6",
    warn: "M12 3l10 18H2zM12 10v5M12 18h.01",
    lock: "M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4",
    user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
    trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    tree: "M4 4h6v6H4zM14 14h6v6h-6zM7 10v7h7",
    list: "M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01",
  };
</script>

{#if name === "gitlab"}
  <svg width={size} height={size} viewBox="0 0 24 24" role={title ? "img" : undefined} aria-label={title || undefined} aria-hidden={title ? undefined : "true"}>
    <path d="M12 21L3 13l2-9 3 7h8l3-7 2 9z" fill="#FC6D26" stroke="#FC6D26" stroke-width="1.5" stroke-linejoin="round" />
  </svg>
{:else}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" role={title ? "img" : undefined} aria-label={title || undefined} aria-hidden={title ? undefined : "true"}>
    <path d={P[name] ?? ""} />
  </svg>
{/if}
