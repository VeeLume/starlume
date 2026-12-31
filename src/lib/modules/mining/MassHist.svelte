<script lang="ts">
  // A rock type's masses from its rolls, each bar in the class the ship has at
  // that mass. The line is the rolled rock; dragging it rolls the one closest
  // to where it is let go.
  import type { MassBucketView } from "$lib/bindings";
  import { CLASSES, int, kt } from "./format";

  let {
    buckets,
    value,
    onmass,
  }: {
    buckets: MassBucketView[];
    value: number;
    onmass: (mass: number) => void;
  } = $props();

  const top = $derived(buckets.at(-1)?.to ?? 1);
  const most = $derived(Math.max(1, ...buckets.map((b) => b.count)));
  const share = $derived(Math.min(Math.max(value, 0), top) / top);
  const hueOf = (c: string | null) => CLASSES.find((x) => x.id === c)?.hue ?? "var(--text-dim)";
  const on = $derived(buckets.findIndex((b) => value >= b.from && value < b.to));
</script>

<div class="hist">
  <span class="at" style:left="{share * 100}%" style:transform="translateX(-{share * 100}%)">{int(value)} t</span>
  <div class="plot">
    {#each buckets as b, i (i)}
      <i class:on={i === on} style:height="{(b.count / most) * 100}%" style:--hue={hueOf(b.class)}></i>
    {/each}
    <u style:left="{share * 100}%"></u>
    <input
      type="range"
      min="0"
      max={top}
      step={top / 400}
      value={Math.min(value, top)}
      aria-label="The mass to roll, in tonnes"
      oninput={(e) => onmass(Number(e.currentTarget.value))}
    />
  </div>
  <div class="axis">
    {#each [0, 0.25, 0.5, 0.75, 1] as t (t)}<span style:left="{t * 100}%" style:transform="translateX(-{t * 100}%)">{kt(top * t)}{t === 1 ? " t" : ""}</span>{/each}
  </div>
</div>

<style>
  .hist {
    position: relative;
    padding-top: 22px;
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
  }
  .at {
    position: absolute;
    top: 0;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
    color: var(--text-strong);
  }
  .plot {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 116px;
    border-bottom: 1px solid var(--border);
  }
  .plot:focus-within {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  i {
    flex: 1;
    min-height: 1px;
    border-radius: 2px 2px 0 0;
    background: color-mix(in srgb, var(--hue) 85%, transparent);
  }
  i.on {
    background: var(--hue);
  }
  u {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: var(--text-strong);
    pointer-events: none;
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: ew-resize;
  }
  .axis {
    position: relative;
    height: 18px;
    margin-top: 4px;
    color: var(--text-dim);
  }
  .axis span {
    position: absolute;
    white-space: nowrap;
  }
</style>
