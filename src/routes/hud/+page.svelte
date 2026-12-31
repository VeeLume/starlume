<script lang="ts">
  // The overlay window's page (overlay.rs, decision 01a20c94): transparent,
  // click-through, over the game. The root layout renders it bare — no
  // shell, no startup hydration. It draws what the layers push, as the Overlay
  // page sets it (followed live), and tells Rust where its pieces stand, so
  // that their shade follows how bright the game is there (overlay_glass.rs).
  // Pieces stand at fixed places and never move with the game's HUD: following
  // it was jumpy, since the laser shakes it (2026-11-25).
  import { onMount } from "svelte";
  import { commands } from "$lib/bindings";
  import { steps as stepsOf } from "$lib/modules/mining/format";
  import { type Instruction, instruction } from "$lib/modules/mining/overlayHud";
  import { type LivePlateData, liveParts, rockOf, waitOf } from "$lib/modules/mining/plates";
  import { darkOf } from "$lib/overlay/light";
  import Overlay from "$lib/overlay/Overlay.svelte";
  import { placesIn } from "$lib/overlay/setups";
  import type { Shown } from "$lib/overlay/shown";
  import { REF, type SpotId } from "$lib/overlay/spots";
  import {
    followAir,
    followLight,
    followMining,
    followNav,
    followNeeds,
    followPull,
    followShip,
    followStops,
    overlayStore,
  } from "$lib/state/overlay.svelte";
  import { followSettings, loadSettings, settingsStore } from "$lib/state/settings.svelte";

  onMount(() => {
    document.documentElement.classList.add("overlay-window");
    void loadSettings();
    const follows = [followMining, followNav, followNeeds, followAir, followStops, followPull, followLight, followShip, followSettings].map((f) => f());
    return () => follows.forEach((f) => void f.then((stop) => stop()));
  });

  const settings = $derived(settingsStore.current);
  const debug = $derived(import.meta.env.DEV ? settings?.overlay_debug : undefined);

  let width = $state(REF.w);
  let height = $state(REF.h);

  // The mining layer: the rock, and what to set the laser to at the charge now.
  const phase = $derived(overlayStore.phase);
  const live = $derived(overlayStore.live);
  const view = $derived(phase?.kind === "shown" ? overlayStore.mining : null);
  // Extraction mode: the arc is the cargo gauge, nothing is being cracked.
  const extraction = $derived(live?.extraction ?? false);
  const parts = $derived(view && !extraction ? liveParts(view) : null);
  const guide = $derived(view?.report?.yours?.guide ?? null);
  const nowTodo = $derived(live && guide ? instruction(stepsOf(guide), guide, live.charge, live.throttle) : null);
  // The arc lost (glare): the last instruction stays, dimmed.
  let lastTodo = $state<Instruction | null>(null);
  $effect(() => {
    if (nowTodo) lastTodo = nowTodo;
  });
  $effect(() => {
    // a new rock starts without one
    void view;
    lastTodo = null;
  });
  const laser = $derived.by((): LivePlateData | null => {
    const todo = nowTodo ?? lastTodo;
    if (!parts || !todo || !settings) return null;
    const has = (fact: string) => settings.overlay_mining.live_facts.includes(fact);
    return {
      todo,
      charge: live?.charge ?? null,
      ...parts,
      lost: !overlayStore.arc || !live,
      show: { charge: has("charge"), bar: has("bar"), next: has("next") },
    };
  });

  const shown = $derived<Shown>({
    rock: phase
      ? {
          wait: waitOf(phase),
          rock: view && settings ? rockOf(view, new Set(settings.overlay_mining.rock_facts), extraction) : null,
          charge: extraction ? null : (live?.charge ?? null),
        }
      : null,
    laser,
    nav: overlayStore.nav,
    stops: overlayStore.stops,
    needs: overlayStore.needs,
    air: overlayStore.air,
    pull: overlayStore.pull,
  });

  const dark = $derived(
    settings?.overlay_dark ? Object.fromEntries(Object.entries(overlayStore.light).map(([id, light]) => [id, darkOf(light)])) : {},
  );

  // Several change at once: they are told together.
  const boxes = new Map<SpotId, DOMRect>();
  let told: ReturnType<typeof setTimeout> | undefined;
  function onbox(id: SpotId, box: DOMRect | null) {
    if (box) boxes.set(id, box);
    else boxes.delete(id);
    clearTimeout(told);
    told = setTimeout(() => {
      const k = window.devicePixelRatio;
      void commands.overlayGlassWatch([...boxes].map(([id, b]) => ({ id, x: b.x * k, y: b.y * k, w: b.width * k, h: b.height * k })));
    }, 40);
  }
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

{#if settings}
  <div class="hud">
    <Overlay {shown} {settings} places={placesIn(settings, overlayStore.ship)} screen={{ w: width, h: height }} {dark} {onbox} />
  </div>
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
  .hud {
    position: fixed;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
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
