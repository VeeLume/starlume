<script lang="ts">
  // A rock's mix at a glance: a cube for each ore and quality, as large in
  // volume as its share. They stand on one line, since nothing says where in
  // the rock an ore sits.
  import OreCube from "$lib/components/OreCube.svelte";
  import type { Part } from "./ores";

  let { parts }: { parts: Part[] } = $props();

  /** Pixels a side at 64% of the rock; where they need more room than there
   *  is, all shrink alike. */
  const SIDE = 134;
  const shown = $derived(parts.filter((p) => p.percent > 0.5));
</script>

<div class="wrap"><div class="mix">
  {#each shown as p, i (i)}
    <span style:flex-basis="{Math.cbrt(p.percent / 64) * SIDE}px" data-tip="{p.name}{p.quality === null ? '' : `, quality ${p.quality}`}, {Math.round(p.percent)}%"
      ><OreCube hue={p.hue} /></span
    >
  {/each}
</div></div>

<style>
  .wrap {
    container-type: inline-size;
  }
  .mix {
    display: flex;
    align-items: flex-end;
    gap: 12px;
    min-height: min(168px, 43cqw);
    padding-bottom: 16px;
  }
  span {
    flex: 0 1 auto;
    min-width: 0;
  }
</style>
