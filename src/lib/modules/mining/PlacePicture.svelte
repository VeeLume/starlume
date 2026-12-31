<script lang="ts">
  // A place as a picture (places.ts). The one part that draws one, so
  // sc-projector's pictures can take over here.
  import { artOf, type Picture } from "./places";

  let { picture, size }: { picture: Picture; size: number } = $props();
</script>

<svg viewBox="0 0 100 100" style:width="{size}px" style:--hue="var({picture.hue})" aria-hidden="true">
  {#each artOf(picture) as s (s.tone)}<path d={s.d} style:--tone="{s.tone}%" />{/each}
</svg>

<style>
  svg {
    display: block;
    flex: none;
    height: auto;
    overflow: visible;
  }
  path {
    --face: color-mix(in oklab, color-mix(in oklab, var(--hue) 62%, var(--muted-foreground)) var(--tone), var(--sunk));
    fill: var(--face);
    stroke: var(--face);
    stroke-width: 0.6;
  }
</style>
