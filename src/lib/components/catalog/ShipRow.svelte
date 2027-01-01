<script lang="ts">
  // A row of Mission ships: the ship, up to three of its parts no shop sells,
  // how many missions bring it, and as the largest thing how many such parts it
  // has. With a part picked, that one leads, and the figure is in how many of
  // the ship's loadouts it is.
  import { lookOf, shipLook } from "$lib/catalog/look";
  import { fmtN, plural } from "$lib/catalog/model";
  import { missionsOf, partsThatFit, wantedOf, type Ship } from "$lib/catalog/ships";

  let {
    ship,
    selected,
    carries,
    faction,
    priced,
    room = $bindable(0),
    onclick,
  }: {
    ship: Ship;
    selected: boolean;
    /** The picked part's GUID, "" for none. */
    carries: string;
    /** The picked faction's key: only its missions count. */
    faction: string;
    priced: boolean;
    /** How wide the parts' column is, the same in every row; 0 until measured. */
    room?: number;
    onclick: () => void;
  } = $props();

  const look = $derived(shipLook(ship.kind));
  const Icon = $derived(look.icon);
  const picked = $derived(carries ? ship.parts.find((p) => p.guid === carries) : undefined);
  const wanted = $derived(wantedOf(ship, priced));
  const parts = $derived(picked ? [picked, ...wanted.filter((p) => p !== picked)] : wanted);
  const tags = $derived.by(() => {
    const names = parts.map((p) => p.name);
    if (!room) return partsThatFit(names, Infinity);
    return partsThatFit(names, (room * 16) / parseFloat(getComputedStyle(document.documentElement).fontSize));
  });
  const more = $derived(wanted.length - (picked && wanted.includes(picked) ? 1 : 0));
  const missions = $derived(missionsOf(ship, faction));
</script>

<button type="button" class="row" class:on={selected} aria-pressed={selected} style:--hue={look.hue} {onclick}>
  <span class="tile"><Icon size={15} /></span>
  <span class="cell"><b data-tip={ship.name}>{ship.name}</b><small>{ship.role ?? ""}</small></span>
  <span class="parts" bind:clientWidth={room}>
    {#each parts.slice(0, tags) as p (p.guid)}
      {@const { icon: Part, hue } = lookOf(p.shelf.name)}
      <span class="part" class:lead={p === picked} style:--hue={hue} data-tip={p.name}><Part size={13} /><span>{p.name}</span></span>
    {/each}
    {#if parts.length > tags}<small>+{parts.length - tags}</small>{/if}
  </span>
  <span class="num missions"><span>{fmtN(missions)}</span><small>{missions === 1 ? "mission" : "missions"}</small></span>
  <span class="num sum">
    {#if picked}
      <span><b>{fmtN(picked.carrying)} of {fmtN(ship.loadouts)}</b><small class="wide">{ship.loadouts === 1 ? "loadout" : "loadouts"}</small></span>
      <small class="wide">{more ? `${fmtN(more)} more ${priced ? "not in shops" : "on it"}` : "no other such part"}</small>
      <small class="narrow">{ship.loadouts === 1 ? "loadout" : "loadouts"}</small>
    {:else if !priced}
      <span><b>{fmtN(ship.parts.length)}</b></span><small>{ship.parts.length === 1 ? "part" : "parts"}</small>
    {:else if ship.unsold.length}
      <span><b>{fmtN(ship.unsold.length)}</b><small class="wide">not in shops</small></span>
      <small class="wide">of {plural(ship.parts.length, "part")}</small>
      <small class="narrow">not in shops</small>
    {:else}
      <span class="plain">All in shops</span><small>{plural(ship.parts.length, "part")}</small>
    {/if}
  </span>
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 20rem 54px 130px;
    column-gap: 12px;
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
  .tile {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .on .tile {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
  }
  .cell,
  .num {
    min-width: 0;
  }
  .cell > *,
  .num > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .parts {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
  }
  .parts small {
    flex: none;
  }
  .part {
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
  }
  .part > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .part > :global(svg) {
    flex: none;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .on .part {
    background: color-mix(in oklab, var(--hue) 26%, var(--background));
  }
  .row .part.lead {
    background: color-mix(in oklab, var(--hue) 42%, var(--background));
    font-weight: var(--weight-semibold);
  }
  .num {
    text-align: right;
  }
  .sum b {
    font-size: 1.125rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  .sum span > small {
    margin-left: 5px;
  }
  .plain {
    color: var(--text-dim);
  }
  .row .narrow {
    display: none;
  }
  /* Beside the pane in a smaller window: the pane has the rest. */
  @container rows (max-width: 799px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 13rem 50px 74px;
    }
    .row .wide {
      display: none;
    }
    .row .narrow {
      display: block;
    }
  }
  @container rows (max-width: 619px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 9.5rem 50px 74px;
      column-gap: 10px;
    }
  }
  @container rows (max-width: 519px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 50px 74px;
    }
    .parts {
      display: none;
    }
  }
</style>
