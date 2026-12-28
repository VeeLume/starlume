<script lang="ts">
  // The Overlay page's preview of the thirst and hunger layer: the chips at
  // their spot over an example frame of the game.
  import GamePart from "./GamePart.svelte";
  import NeedsStrip from "./NeedsStrip.svelte";
  import { EXAMPLE, SPOT } from "./needs";

  let { on }: { on: boolean } = $props();
</script>

<GamePart view={{ x: 0, y: 960, w: 1200, h: 480 }} alt="The lower left of a cockpit" {on}>
  {#snippet over(at)}
    <NeedsStrip view={EXAMPLE} {...at(SPOT.x, SPOT.y)} />
  {/snippet}
</GamePart>
