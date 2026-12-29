<script lang="ts">
  // The stopping distances over the game, scaled by the screen's height and
  // placed off its middle, as the game's HUD is.
  import type { Stops } from "$lib/bindings";
  import StopsPlate from "./StopsPlate.svelte";
  import { REF, SPOT } from "./stops";

  let { view }: { view: Stops } = $props();

  let width = $state(REF.w);
  let height = $state(REF.h);
  const s = $derived(height / REF.h);
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  <StopsPlate {view} left={width / 2 + (SPOT.x - REF.w / 2) * s} top={SPOT.y * s} />
</div>

<style>
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
</style>
