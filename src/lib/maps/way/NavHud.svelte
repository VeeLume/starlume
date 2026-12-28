<script lang="ts">
  // The navigation layer over the game: its plate at a fixed spot, scaled by
  // the screen's height and centred, as the game's HUD is.
  import type { OverlayNavSettings, OverlayNavView } from "$lib/bindings";
  import NavPlate from "./NavPlate.svelte";
  import { REF, SPOT } from "./plate";

  let { view, settings }: { view: OverlayNavView; settings: OverlayNavSettings } = $props();

  let width = $state(REF.w);
  let height = $state(REF.h);
  const s = $derived(height / REF.h);
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  <NavPlate {view} hidden={settings.hidden ?? []} left={width / 2 + (SPOT.x - REF.w / 2) * s} top={SPOT.y * s} width={SPOT.w * s} />
</div>

<style>
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
</style>
