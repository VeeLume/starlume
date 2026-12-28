<script lang="ts">
  // The Overlay page's preview of the "No air" sign at its spot over an
  // example frame of the game.
  import GamePart from "./GamePart.svelte";
  import NoAirSign from "./NoAirSign.svelte";
  import { EXAMPLE, SPOT } from "./noAir";

  let { on }: { on: boolean } = $props();
</script>

<GamePart view={{ x: 680, y: 100, w: 1200, h: 480 }} alt="The view out of a cockpit" {on}>
  {#snippet over(at)}
    <NoAirSign view={EXAMPLE} {...at(SPOT.x, SPOT.y)} />
  {/snippet}
</GamePart>
