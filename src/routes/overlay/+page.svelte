<script lang="ts">
  // The overlay window's page (overlay.rs, decision 01a20c94): transparent,
  // click-through, over the game. The root layout renders it bare — no
  // shell, no startup hydration. Layers draw here: the mining layer at the
  // game's charge arc and throttle readout. A dev build's debug mode adds
  // a stand-in card.
  import { onMount } from "svelte";
  import OverlayHud from "$lib/modules/mining/OverlayHud.svelte";
  import { followMining, overlayStore } from "$lib/state/overlay.svelte";
  import { settingsStore, loadSettings } from "$lib/state/settings.svelte";

  onMount(() => {
    document.documentElement.classList.add("overlay-window");
    void loadSettings();
    const stop = followMining();
    return () => void stop.then((f) => f());
  });

  const guide = $derived(overlayStore.mining?.report?.yours?.guide ?? null);
  const debug = $derived(
    import.meta.env.DEV ? settingsStore.current?.overlay_debug : undefined,
  );
</script>

{#if overlayStore.arc && guide}
  <OverlayHud arc={overlayStore.arc} live={overlayStore.live} {guide} />
{/if}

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
