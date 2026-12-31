<script lang="ts">
  // A layer's mark: beside a place on the star map, and in the legend.
  import { LAYER, type LayerId } from "$lib/maps/star/layers";

  let { layer, text = "", icon = false, paths }: { layer: LayerId; text?: string; icon?: boolean; paths?: string[] } = $props();
</script>

<span class="tag" class:trip={layer === "trip"} style="--hue: var({LAYER[layer].hue})">
  {#if icon}{#each paths ?? [LAYER[layer].icon] as d (d)}<svg viewBox="0 0 24 24" aria-hidden="true"><path {d} /></svg>{/each}{/if}{text}
</span>

<style>
  .tag {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    box-sizing: border-box;
    border: 1px solid color-mix(in srgb, var(--hue) 70%, transparent);
    border-radius: 999px;
    background: color-mix(in srgb, var(--hue) 24%, var(--bg-sunk));
    font: 500 11px/1 var(--font-mono);
    color: color-mix(in srgb, var(--hue) 55%, var(--text-strong));
  }
  .trip {
    border-color: var(--bg-sunk);
    background: var(--primary);
    font-weight: 700;
    color: var(--on-accent);
  }
  svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
