<script lang="ts">
  // The overlay window's page (overlay.rs, decision 01a20c94): transparent,
  // click-through, over the game. The root layout renders it bare — no
  // shell, no startup hydration. Layers draw here: the mining layer's two
  // plates, the navigation layer's, the thirst and hunger chips, the "No
  // air" sign and the stopping distances, as the Overlay page sets them (followed live). A dev build's
  // debug mode adds a stand-in card.
  import { onMount } from "svelte";
  import OverlayHud from "$lib/modules/mining/OverlayHud.svelte";
  import NavHud from "$lib/maps/way/NavHud.svelte";
  import NeedsHud from "$lib/overlay/NeedsHud.svelte";
  import NoAirHud from "$lib/overlay/NoAirHud.svelte";
  import StopsHud from "$lib/overlay/StopsHud.svelte";
  import { followAir, followMining, followNav, followNeeds, followStops, overlayStore } from "$lib/state/overlay.svelte";
  import { followSettings, settingsStore, loadSettings } from "$lib/state/settings.svelte";

  onMount(() => {
    document.documentElement.classList.add("overlay-window");
    void loadSettings();
    const stop = followMining();
    const stopNav = followNav();
    const stopNeeds = followNeeds();
    const stopAir = followAir();
    const stopStops = followStops();
    const stopSettings = followSettings();
    return () => {
      void stop.then((f) => f());
      void stopNav.then((f) => f());
      void stopNeeds.then((f) => f());
      void stopAir.then((f) => f());
      void stopStops.then((f) => f());
      void stopSettings.then((f) => f());
    };
  });

  const debug = $derived(
    import.meta.env.DEV ? settingsStore.current?.overlay_debug : undefined,
  );
</script>

{#if overlayStore.phase && settingsStore.current}
  <OverlayHud
    phase={overlayStore.phase}
    view={overlayStore.mining}
    arc={overlayStore.arc}
    live={overlayStore.live}
    settings={settingsStore.current.overlay_mining}
  />
{/if}

{#if overlayStore.nav && settingsStore.current}
  <NavHud view={overlayStore.nav} settings={settingsStore.current.overlay_nav} />
{/if}

{#if overlayStore.needs}
  <NeedsHud view={overlayStore.needs} />
{/if}

{#if overlayStore.air}
  <NoAirHud view={overlayStore.air} />
{/if}

{#if overlayStore.stops}
  <StopsHud view={overlayStore.stops} />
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
