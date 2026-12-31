<script lang="ts">
  // What is in a rock: each ore with its quality and share over a bar, the part
  // that is not ore last and quiet.
  import { oreName } from "./format";

  let { rows }: { rows: { name: string; percent: number; quality: number | null }[] } = $props();

  const inert = $derived(Math.max(0, 100 - rows.reduce((s, r) => s + r.percent, 0)));
  const all = $derived([
    ...rows.filter((r) => !/^inert/i.test(r.name)).map((r) => ({ ...r, name: oreName(r.name), inert: false })),
    ...rows.filter((r) => /^inert/i.test(r.name)).map((r) => ({ ...r, name: "Inert", inert: true })),
    ...(inert > 0.05 ? [{ name: "Inert", percent: inert, quality: null, inert: true }] : []),
  ]);
</script>

<div class="comp">
  {#each all as r, i (i)}
    <div class:inert={r.inert}>
      <span class="n">{r.name}</span>
      <small>{r.quality === null ? "" : `Quality ${r.quality}`}</small>
      <span class="v">{r.percent.toFixed(1)}%</span>
      <i><u style:width="{Math.min(100, r.percent)}%"></u></i>
    </div>
  {/each}
</div>

<style>
  .comp {
    container-type: inline-size;
    font-variant-numeric: tabular-nums;
  }
  .comp > div {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 52px;
    gap: 4px 10px;
    align-items: baseline;
    padding: 6px 0;
  }
  .n {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .v {
    text-align: right;
  }
  i {
    grid-column: 1 / -1;
    height: 4px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--muted);
  }
  u {
    display: block;
    height: 100%;
    background: color-mix(in srgb, var(--hue-sand) 70%, transparent);
  }
  .inert .n,
  .inert .v {
    font-weight: 400;
    color: var(--text-dim);
  }
  .inert u {
    background: color-mix(in srgb, var(--text-dim) 35%, transparent);
  }
  @container (min-width: 400px) {
    .comp > div {
      grid-template-columns: minmax(0, 1fr) 90px 150px 52px;
      align-items: center;
    }
    i {
      grid-column: 3;
      grid-row: 1;
    }
    .v {
      grid-column: 4;
    }
  }
</style>
