<script lang="ts">
  // A ship in the list of all ships: what it looks like, what it is, its
  // ratings in its class, what it carries and what it costs. Its mark at the
  // end adds it to the comparison.
  import { Check, Plus } from "lucide-svelte";
  import { shipLook } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";
  import RatingChip from "./RatingChip.svelte";
  import ShipPicture from "./ShipPicture.svelte";
  import type { Measure, Rating } from "./model/fleet";
  import type { ListShip } from "./model/list";
  import { crewTitle } from "./seats";

  let {
    row,
    ratings,
    lead = null,
    selected,
    compared,
    onclick,
    oncompare,
  }: {
    row: ListShip;
    /** Null while they are worked out. */
    ratings: Rating[] | null;
    /** The one to keep where not all have room: what the list is sorted by. */
    lead?: Measure | null;
    selected: boolean;
    compared: boolean;
    onclick: () => void;
    oncompare: () => void;
  } = $props();

  const s = $derived(row.ship);
  const m = $derived(row.market);
  const yours = $derived(!row.owned ? "" : `${row.owned === 1 ? "Yours" : `${row.owned} yours`}${row.rented ? (row.owned === 1 ? ", rented" : `, ${row.rented} rented`) : ""}`);
  /** "Area 18 · ArcCorp · Stanton": the first says where. */
  const at = (place: string) => place.split(" · ")[0];
  const price = $derived(
    m?.buy
      ? { value: fmtN(m.buy.price), under: m.buy.place ? `in ${at(m.buy.place)}` : m.buy.terminal }
      : m?.rent
        ? { value: fmtN(m.rent.price), under: "to rent, a day", quiet: true }
        : { value: "Not sold", under: m?.storeUsd ? `$${fmtN(m.storeUsd)} pledge` : "in game", quiet: true },
  );
</script>

<div class="wrap">
  <button type="button" class="row" class:on={selected} aria-pressed={selected} style:--hue={shipLook(row.kind).hue} {onclick}>
    <span class="pic"><ShipPicture ship={s} /></span>
    <span class="cell">
      <span class="title"><b data-tip={s.name}>{s.name}</b>{#if yours}<em>{yours}</em>{/if}{#if row.since}<em>New in {row.since}</em>{/if}</span>
      <span class="facts">
        {#if s.role}<small>{s.role}</small>{/if}
        {#if m?.pad}<small>Pad {m.pad}</small>{/if}
        <small data-tip={crewTitle(s.seats)}>Crew {s.seats.crew}</small>
      </span>
    </span>
    <span class="ratings" class:one={!!lead}>{#each ratings ?? [] as r (r.id)}<span class:lead={r.id === lead}><RatingChip {r} /></span>{/each}</span>
    <span class="cell end cargo">{s.cargo ? fmtN(s.cargo) : "–"}</span>
    <span class="cell end"><span class:quiet={price.quiet}>{price.value}</span><small>{price.under}</small></span>
  </button>
  <button type="button" class="add" class:in={compared} aria-pressed={compared} aria-label="Compare {s.name}" data-tip={compared ? "Leave out of the comparison" : "Compare"} onclick={oncompare}>
    {#if compared}<Check size={15} />{:else}<Plus size={15} />{/if}
  </button>
</div>

<style>
  .wrap {
    position: relative;
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: var(--ship-columns);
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
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .pic {
    width: 56px;
    height: 34px;
    border-radius: 6px;
  }
  .cell {
    min-width: 0;
  }
  .title,
  .facts {
    display: flex;
    align-items: baseline;
    gap: 9px;
    min-width: 0;
    overflow: hidden;
  }
  b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--weight-semibold);
  }
  em {
    flex: none;
    font-style: normal;
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    color: var(--primary-text);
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
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .ratings {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .end {
    text-align: right;
    font-weight: var(--weight-semibold);
  }
  .end > span,
  .end > small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .end > small {
    font-weight: 400;
  }
  .quiet {
    color: var(--text-dim);
  }
  .add {
    all: unset;
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    color: var(--text-dim);
    cursor: pointer;
  }
  .add:hover {
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
    color: var(--text);
  }
  .add.in {
    background: color-mix(in oklab, var(--primary) 30%, var(--background));
    color: var(--text-strong);
  }
  @container rows (max-width: 799px) {
    .cargo {
      display: none;
    }
  }
  @container rows (max-width: 639px) {
    .ratings {
      display: none;
    }
    .ratings.one {
      display: block;
    }
    .ratings > span:not(.lead) {
      display: none;
    }
  }
</style>
