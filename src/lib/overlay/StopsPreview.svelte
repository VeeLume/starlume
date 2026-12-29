<script lang="ts">
  // The Overlay page's preview of the stopping distances at their spot over
  // an example frame of the game.
  import GamePart from "./GamePart.svelte";
  import StopsPlate from "./StopsPlate.svelte";
  import { EXAMPLE, SPOT } from "./stops";

  let { on }: { on: boolean } = $props();
</script>

<GamePart view={{ x: 400, y: 920, w: 1200, h: 480 }} alt="The lower middle of a cockpit" {on}>
  {#snippet over(at)}
    <StopsPlate view={EXAMPLE} {...at(SPOT.x, SPOT.y)} />
  {/snippet}
</GamePart>
