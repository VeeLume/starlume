<script lang="ts">
  // One row of the Mission ships tab. The columns are the page's
  // `.ship-grid`, shared with its header row.
  import { SOURCE_LOOK } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";
  import type { Ship } from "$lib/catalog/ships";

  let {
    ship,
    selected,
    width = $bindable(0),
    onclick,
  }: {
    ship: Ship;
    selected: boolean;
    /** The row's own width, for the header above the list. */
    width?: number;
    onclick: () => void;
  } = $props();

  const look = SOURCE_LOOK.ship;
  const Icon = look.icon;
  /** As many tags as can be read; 0 is a width not measured yet. */
  const tags = $derived(!width || width >= 900 ? 3 : width >= 640 ? 2 : 1);
  const rest = $derived(ship.unsold.length - tags);
</script>

<button type="button" bind:clientWidth={width} class="ship-grid row" class:on={selected} aria-pressed={selected} style="--hue: {look.hue}" {onclick}>
  <span class="tile"><Icon size={16} /></span>
  <span class="cell">
    <span class="name" title={ship.name}>{ship.name}</span>
    {#if ship.role}<small>{ship.role}</small>{/if}
  </span>
  <span class="num">{fmtN(ship.missions.length)}</span>
  <span class="num">{fmtN(ship.parts.length)}</span>
  <span class="tags">
    {#each ship.unsold.slice(0, tags) as p (p.guid)}<span class="tag">{p.name}</span>{/each}
    {#if rest > 0}<span class="rest">+{rest}</span>{/if}
  </span>
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    height: 50px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 65%, transparent);
    font-size: 0.875rem;
    color: var(--text);
    cursor: pointer;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .row.on {
    background: color-mix(in srgb, var(--primary) 12%, transparent);
    box-shadow: inset 2px 0 0 var(--primary);
  }
  .tile {
    display: grid;
    place-items: center;
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    border: 1px solid color-mix(in srgb, var(--hue) 26%, var(--border));
    border-radius: var(--radius);
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
    background: color-mix(in srgb, var(--hue) 12%, var(--bg-raised));
  }
  .cell {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    line-height: 1.25;
  }
  .cell > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .tags {
    display: flex;
    flex-wrap: nowrap;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
  }
  .tag {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 2px 7px;
    border-radius: var(--radius-chip);
    font-size: 0.75rem;
    color: color-mix(in srgb, var(--hue) 60%, var(--text-strong));
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  .rest {
    flex: none;
    font-size: 0.75rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
</style>
