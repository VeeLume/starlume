<script lang="ts">
  // A row of Items: an item, or an armour with its pieces, and the easiest way
  // to get it, its price the largest thing; with a place picked, what that
  // place asks. The other ways are small marks. What comes in several colours
  // or versions opens them under itself, each a row like it. The name is the
  // row's button, stretched under the rest.
  import { Bookmark, Target } from "lucide-svelte";
  import Chevron from "$lib/components/Chevron.svelte";
  import { atPlace, easiest, factsOf, variantWord, type Around, type Heading, type Place, type Row } from "$lib/catalog/browse";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { SOURCES, SOURCE_NAME, fmtN } from "$lib/catalog/model";
  import { plansStore } from "$lib/state/plans.svelte";
  import ItemPlan from "./ItemPlan.svelte";

  let {
    row,
    selected,
    heading,
    place,
    around,
    held,
    plans,
    onpick,
    ontoggle,
  }: {
    row: Row;
    selected: boolean;
    /** What the heading above says of it already. */
    heading: Heading;
    place: Place | null;
    around: Around;
    held: number;
    /** The Plans module is on. */
    plans: boolean;
    onpick: () => void;
    ontoggle: () => void;
  } = $props();

  const look = $derived(lookOf(row.entry.kind));
  const Icon = $derived(look.icon);
  const facts = $derived(factsOf(row, heading));
  const way = $derived(place ? atPlace(row.members, place, around) : easiest(row.members, around));
  const wayLook = $derived(way && SOURCE_LOOK[way.source]);
  const others = $derived(SOURCES.filter((s) => s !== way?.source && row.members.some((m) => m.item.sources.includes(s))));
  const words = $derived(`${row.more} ${variantWord(row.entry)}s`);
  const one = $derived(row.members.length === 1 ? row.members[0].item : null);
  /** What several have in Plans together: planned wins over bookmarked. */
  const mark = $derived.by(() => {
    if (one || !plans) return "";
    const own = row.members.flatMap((m) => plansStore.itemOf(m.item.guids) ?? []);
    return own.some((p) => !p.parked) ? "planned" : own.length ? "bookmarked" : "";
  });
</script>

<div class="row" class:sub={row.sub} class:on={selected} data-open style:--hue={look.hue}>
  <span>{#if !row.sub}<span class="tile"><Icon size={15} /></span>{/if}</span>
  <span class="what">
    <span class="title">
      <button type="button" class="hit" aria-pressed={selected} onclick={onpick}><b>{row.title}</b></button>
      {#if row.more}
        <button type="button" class="more over" aria-expanded={row.open} aria-label="{words} of {row.title}" onclick={ontoggle}>{words}<Chevron open={row.open} dir="right" /></button>
      {/if}
    </span>
    {#if facts.length}<span class="facts">{#each facts as f, i (i)}<small>{f}</small>{/each}</span>{/if}
  </span>
  <span class="ways">
    {#if way && wayLook}
      {@const Way = wayLook.icon}
      <span class="first over" style:--hue={wayLook.hue} role="img" aria-label={SOURCE_NAME[way.source]} data-tip={SOURCE_NAME[way.source]}><Way size={15} /></span>
    {/if}
    {#each others as s (s)}
      {@const Other = SOURCE_LOOK[s].icon}
      <span class="other over" style:--hue={SOURCE_LOOK[s].hue} role="img" aria-label={SOURCE_NAME[s]} data-tip={SOURCE_NAME[s]}><Other size={14} /></span>
    {/each}
  </span>
  <span class="held">{#if held}<span>{fmtN(held)}</span><small>held</small>{/if}</span>
  <span class="cost">
    {#if way}
      <span class="sum" class:words={!way.unit}>{#if way.from}<small>from</small>{/if}<b>{way.figure}</b>{#if way.unit}<small>{way.unit}</small>{/if}</span>
      <small class="under">{way.under}</small>
    {:else}
      <small>No known source</small>
    {/if}
  </span>
  <span class="end over">
    {#if one}
      <ItemPlan item={one} small />
    {:else if mark}
      {@const tip = `One of them is ${mark}`}
      <span class="mark" class:second={mark === "bookmarked"} data-tip={tip} role="img" aria-label={tip}
        >{#if mark === "planned"}<Target size={14} />{:else}<Bookmark size={14} fill="currentColor" />{/if}</span
      >
    {/if}
  </span>
</div>

<style>
  .row {
    position: relative;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 108px 40px 176px 52px;
    column-gap: 14px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.3;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .row.sub {
    height: 38px;
  }
  /* Its colours hang from the row that opened them. */
  .sub::before {
    content: "";
    position: absolute;
    left: 24px;
    top: 0;
    bottom: 0;
    width: 1px;
    background: color-mix(in oklab, var(--hue) 35%, var(--background));
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  .tile,
  .first {
    display: grid;
    flex: none;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .on .tile,
  .on .first {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
  }
  .first {
    width: 26px;
    height: 26px;
    border-radius: 6px;
  }
  .what {
    min-width: 0;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .hit {
    all: unset;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  /* The whole row. */
  .hit::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: var(--radius);
  }
  .hit:focus-visible::before,
  .more:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  /* One line: a fact that has no room wraps out of sight as a whole. */
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
    height: 1rem;
    overflow: hidden;
    font-size: 0.75rem;
    line-height: 1rem;
  }
  .facts small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub .what {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  .sub .title {
    flex: none;
    max-width: 70%;
  }
  .sub .hit b {
    font-weight: 400;
  }
  .sub .facts {
    flex: 1;
    min-width: 0;
  }
  .over {
    position: relative;
  }
  .more {
    all: unset;
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 3px;
    height: 20px;
    padding: 0 5px;
    margin-left: -5px;
    border-radius: 5px;
    font-size: 0.75rem;
    white-space: nowrap;
    color: var(--text-dim);
    cursor: pointer;
  }
  .more:hover {
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
    color: var(--text);
  }
  .ways {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .other {
    display: grid;
    color: color-mix(in oklab, var(--hue) 75%, var(--foreground));
  }
  .held,
  .cost {
    min-width: 0;
    text-align: right;
  }
  .held > *,
  .cost > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .held > span {
    color: var(--success-text);
  }
  .sum b {
    font-size: 1.125rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  .sum small:first-child {
    margin-right: 5px;
  }
  .sum small:last-child {
    margin-left: 5px;
  }
  .sum.words b {
    font-size: 0.875rem;
  }
  .sub .sum b {
    font-size: 1rem;
  }
  .end {
    display: flex;
    justify-content: flex-end;
  }
  /* Where Plan and Bookmark stand in the rows that have them. */
  .mark {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-right: 28px;
    color: var(--primary-text);
  }
  .mark.second {
    margin-right: 0;
    color: var(--hue-sand);
  }
  /* Beside the pane in a smaller window: the pane has the rest. */
  @container rows (max-width: 699px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 26px 40px 160px 52px;
      column-gap: 12px;
    }
    .other {
      display: none;
    }
  }
  @container rows (max-width: 599px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 26px 34px 176px;
    }
    .end {
      display: none;
    }
  }
  @container rows (max-width: 479px) {
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 26px 150px;
      column-gap: 10px;
    }
    .held {
      display: none;
    }
  }
</style>
