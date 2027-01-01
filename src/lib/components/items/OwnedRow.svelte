<script lang="ts">
  // A row of My Items' pages: what it is, what sets it apart, one figure, and
  // where it is.
  import type { Component } from "svelte";
  import OreCube from "$lib/components/OreCube.svelte";
  import { pillsThatFit, type RowView } from "./view";

  let {
    row,
    selected,
    room = $bindable(0),
    onclick,
  }: {
    row: RowView;
    selected: boolean;
    /** How wide the pills' column is, the same in every row; 0 until measured. */
    room?: number;
    onclick: () => void;
  } = $props();

  const Icon = $derived(row.icon as Component<{ size?: number }>);
  const shown = $derived(pillsThatFit(row.pills, room ? (room * 16) / parseFloat(getComputedStyle(document.documentElement).fontSize) : Infinity));
</script>

<button type="button" class="row" class:on={selected} aria-pressed={selected} style:--hue={row.hue} {onclick}>
  {#if row.ore}<span class="ore"><OreCube hue={row.ore.hue} gem={row.ore.gem} size={row.ore.gem ? 17 : 25} /></span>{:else}<span class="tile"><Icon size={15} /></span>{/if}
  <span class="cell">
    <span class="title"><b data-tip={row.title}>{row.title}</b>{#if row.alike}<small>{row.alike}</small>{/if}</span>
    <span class="facts">{#each row.facts as f, i (i)}<small>{f}</small>{/each}</span>
  </span>
  <span class="pills" bind:clientWidth={room}>
    {#each row.pills.slice(0, shown) as p, i (i)}
      {@const Mark = p.icon as Component<{ size?: number }>}
      <span class="pill {p.tone ?? ''}" class:hollow={p.hollow} class:quality={p.quality} style:--hue={p.hue} data-tip={p.tip}>
        {#if p.icon}<Mark size={13} />{/if}<span>{p.name}</span>{#if p.value}<b>{p.value}</b>{/if}
      </span>
    {/each}
    {#if row.pills.length > shown}<small>+{row.pills.length - shown}</small>{/if}
  </span>
  <span class="cell end"><span class="figure {row.tone ?? ''}">{row.figure}</span><small>{row.label}</small></span>
  <span class="cell end at"><span data-tip={row.place}>{row.place}</span><small data-tip={row.under}>{row.under}</small></span>
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) minmax(0, 18.5rem) 62px 9.75rem;
    column-gap: 13px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.3;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  .row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .tile,
  .ore {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
  }
  .tile {
    border-radius: 7px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .on .tile {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
  }
  .cell {
    min-width: 0;
  }
  .cell > small,
  .cell > span:not(.title, .facts),
  .title > b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title,
  .facts {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    overflow: hidden;
  }
  /* A fact that does not fit beside the first drops whole. */
  .facts {
    flex-wrap: wrap;
    gap: 0 14px;
    height: 1rem;
  }
  .facts > small {
    max-width: 100%;
    overflow: hidden;
    line-height: 1rem;
    text-overflow: ellipsis;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    flex: none;
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .pills {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 24px;
    padding: 0 8px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
    font-size: 0.75rem;
    font-weight: 500;
    white-space: nowrap;
  }
  .pill > span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pill > :global(svg) {
    flex: none;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .on .pill {
    background: color-mix(in oklab, var(--hue) 26%, var(--background));
  }
  .row .pill.hollow {
    background: none;
    box-shadow: inset 0 0 0 1px var(--border);
    font-weight: 400;
    color: var(--text-dim);
  }
  .pill.good {
    --hue: var(--success);
  }
  .pill.bad {
    --hue: var(--destructive);
  }
  .pill.warn {
    --hue: var(--warning);
  }
  .pill.good > b {
    color: var(--success-text);
  }
  .pill.bad > b {
    color: var(--destructive-text);
  }
  .quality > span {
    font-weight: 700;
    color: var(--text-dim);
  }
  .quality > b {
    font-weight: 400;
  }
  .quality.good {
    --hue: inherit;
  }
  .quality.good > span {
    color: var(--success-text);
  }
  .quality.good > b {
    color: inherit;
  }
  .end {
    text-align: right;
  }
  .figure {
    font-size: 1rem;
    line-height: 1.25;
    color: var(--text-strong);
  }
  .figure.good {
    color: var(--success-text);
  }
  .at > span {
    font-weight: 500;
  }
  /* Beside the pane in a smaller window: the pane has the rest. */
  @container rows (max-width: 799px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) minmax(0, 13rem) 58px 7.5rem;
      column-gap: 11px;
    }
  }
  @container rows (max-width: 619px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 58px 7.5rem;
    }
    .pills {
      display: none;
    }
  }
</style>
