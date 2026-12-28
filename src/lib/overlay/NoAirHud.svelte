<script lang="ts">
  // The "No air" sign over the game, scaled by the screen's height and
  // placed off its middle, as the game's HUD is.
  import type { NoAirView } from "$lib/bindings";
  import NoAirSign from "./NoAirSign.svelte";
  import { REF, SPOT } from "./noAir";

  let { view }: { view: NoAirView } = $props();

  let width = $state(REF.w);
  let height = $state(REF.h);
  const s = $derived(height / REF.h);
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  <NoAirSign {view} left={width / 2 + (SPOT.x - REF.w / 2) * s} top={SPOT.y * s} />
</div>

<style>
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
</style>
