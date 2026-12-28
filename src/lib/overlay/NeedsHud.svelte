<script lang="ts">
  // The thirst and hunger layer over the game: the strip below the game's
  // own cards, scaled by the screen's height and placed off its middle, as
  // the game's HUD is.
  import type { OverlayNeedsView } from "$lib/bindings";
  import NeedsStrip from "./NeedsStrip.svelte";
  import { REF, SPOT } from "./needs";

  let { view }: { view: OverlayNeedsView } = $props();

  let width = $state(REF.w);
  let height = $state(REF.h);
  const s = $derived(height / REF.h);
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  <NeedsStrip {view} left={width / 2 + (SPOT.x - REF.w / 2) * s} top={SPOT.y * s} />
</div>

<style>
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
</style>
