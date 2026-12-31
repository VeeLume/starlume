<script lang="ts">
  // A loadout's comfort zone: every rock you'd meet as the outline, by mass
  // on the finder's log scale, height for how often, coloured by the class
  // the loadout has there: green where it is comfortable, grey where it
  // cannot break, apricot where it has too much power. `mirror` draws a
  // second loadout below the line on the same rocks, in the same height, so
  // nothing moves (the try-out above, the saved one below). `top` is the
  // shared scale when several are drawn together.
  import { BIN_HUES, BINS, STACK } from "./comfort";
  import { MASS_SCALE, massAt } from "./format";

  let {
    bins,
    mirror = null,
    top,
    height,
    axis = false,
  }: {
    bins: number[][];
    mirror?: number[][] | null;
    top: number;
    height: number;
    axis?: boolean;
  } = $props();

  /** Below this a class is not worth its sliver. */
  const LEAST = 0.2;
  const STEP = 10;

  const half = $derived(mirror ? height / 2 : height);
  /** One path per class. */
  function paths(list: number[][], up: boolean): { d: string; c: number }[] {
    const d = BIN_HUES.map(() => "");
    list.forEach((bin, j) => {
      let y = 0;
      for (const c of STACK) {
        const h = (bin[c] / top) * (half - 1);
        if (h < LEAST) continue;
        d[c] += `M${j * STEP} ${(up ? half - y - h : half + 1 + y).toFixed(1)}h${STEP - 1}v${h.toFixed(1)}h${1 - STEP}Z`;
        y += h;
      }
    });
    return d.flatMap((d, c) => (d ? [{ d, c }] : []));
  }
  const shapes = $derived([...paths(bins, true), ...(mirror ? paths(mirror, false) : [])]);
</script>

<div class="zone">
  <svg viewBox="0 0 {BINS * STEP} {height + 1}" preserveAspectRatio="none" style:height="{height}px" role="img" aria-label="Rocks by mass, coloured by how they go">
    <line x1="0" x2={BINS * STEP} y1={half + 0.5} y2={half + 0.5} />
    {#each shapes as s, i (i)}<path d={s.d} class:grey={s.c === 4} style:--hue={BIN_HUES[s.c]} />{/each}
  </svg>
  {#if mirror}<span class="which">Try-out</span><span class="which below" style:top="{height - 16}px">Saved</span>{/if}
  {#if axis}
    <div class="axis">
      {#each MASS_SCALE.ticks as [m, l] (m)}<span style:left="{massAt(m)}%">{l}</span>{/each}
    </div>
  {/if}
</div>

<style>
  .zone {
    position: relative;
    min-width: 0;
  }
  svg {
    display: block;
    width: 100%;
  }
  line {
    stroke: var(--border);
    vector-effect: non-scaling-stroke;
  }
  path {
    fill: color-mix(in srgb, var(--hue) 78%, transparent);
  }
  .grey {
    fill: color-mix(in srgb, var(--hue) 45%, transparent);
  }
  .which {
    position: absolute;
    top: 0;
    left: 0;
    font-size: 0.75rem;
    line-height: 16px;
    color: var(--text-dim);
  }
  .axis {
    position: relative;
    height: 22px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .axis span {
    position: absolute;
    top: 4px;
    transform: translateX(-50%);
    white-space: nowrap;
  }
</style>
