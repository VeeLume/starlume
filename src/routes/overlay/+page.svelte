<script lang="ts">
  // The overlay window's page (overlay.rs, decision 01a20c94): transparent,
  // click-through, over the game. The root layout renders it bare — no
  // shell, no startup hydration. Layers draw here; none has shipped yet, so
  // a dev build's debug mode shows a stand-in card to place and style them.
  import { onMount } from "svelte";
  import { settingsStore, loadSettings } from "$lib/state/settings.svelte";

  onMount(() => {
    document.documentElement.classList.add("overlay-window");
    void loadSettings();
  });

  const debug = $derived(
    import.meta.env.DEV ? settingsStore.current?.overlay_debug : undefined,
  );
</script>

{#if debug && debug.mode !== "off"}
  <div class="debug-card">
    <span class="debug-title">Overlay</span>
    <span class="debug-mode">
      {debug.mode === "always" ? "debug: always shown" : `debug: over ${debug.exe}`}
    </span>
  </div>
{/if}

<style>
  .debug-card {
    position: fixed;
    top: 220px;
    left: 40px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg) 78%, transparent);
  }
  .debug-title {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--text-strong);
  }
  .debug-mode {
    font-family: var(--font-mono);
    font-size: 0.85rem;
    color: var(--text-dim);
  }
</style>
