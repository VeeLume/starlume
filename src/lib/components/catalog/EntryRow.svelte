<script lang="ts">
  // A row of Items: an item, or an armour with its pieces, and the easiest way
  // to get it; with a place picked, what that place asks. What comes in several
  // colours or versions opens them under itself, each a row like it. The name
  // is the row's button, stretched under the rest.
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

<div class="row" class:sub={row.sub} class:on={selected} data-open>
  <span>{#if !row.sub}<span class="tile" style:--hue={look.hue}><Icon size={15} /></span>{/if}</span>
  <button type="button" class="hit" aria-pressed={selected} onclick={onpick}>
    <b>{row.title}</b>
    <small>{#each facts as f, i (i)}<span>{f}</span>{/each}</small>
  </button>
  <span class="over">
    {#if row.more}
      <button type="button" class="more" aria-expanded={row.open} aria-label="{words} of {row.title}" onclick={ontoggle}>{words}<Chevron open={row.open} dir="right" /></button>
    {/if}
  </span>
  <span class="way">
    {#if way && wayLook}
      {@const Way = wayLook.icon}
      <span class="icon" style:color={wayLook.hue} role="img" aria-label={SOURCE_NAME[way.source]}><Way size={16} /></span>
      <span class="cell"><span>{way.figure}</span><small>{way.under}</small></span>
    {:else}
      <span></span><span class="cell none">No known source</span>
    {/if}
  </span>
  <span class="others">
    {#each others as s (s)}
      {@const Other = SOURCE_LOOK[s].icon}
      <span class="icon over" style:color={SOURCE_LOOK[s].hue} role="img" aria-label={SOURCE_NAME[s]} data-tip={SOURCE_NAME[s]}><Other size={14} /></span>
    {/each}
  </span>
  <span class="cell held">{#if held}<span>{fmtN(held)}</span><small>held</small>{/if}</span>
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
    grid-template-columns: 28px minmax(0, 1fr) auto 200px 92px 40px 52px;
    column-gap: 14px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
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
    left: 23px;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--border);
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: var(--accent);
  }
  .tile {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  .hit {
    all: unset;
    min-width: 0;
    cursor: pointer;
  }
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
  .hit > *,
  .cell > * {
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
  }
  small span {
    margin-right: 12px;
  }
  .sub .hit {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  .sub b {
    flex: none;
    max-width: 70%;
    font-weight: 400;
  }
  .sub .hit small {
    min-width: 0;
  }
  .cell {
    min-width: 0;
  }
  .over {
    position: relative;
  }
  .more {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 6px;
    border-radius: var(--radius);
    font-size: 0.75rem;
    white-space: nowrap;
    color: var(--text-dim);
    cursor: pointer;
  }
  .more:hover {
    background: var(--secondary-hover, var(--accent));
    color: var(--text);
  }
  .way {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr);
    gap: 10px;
    align-items: center;
    min-width: 0;
  }
  .icon {
    display: grid;
  }
  .none {
    color: var(--text-dim);
  }
  .others {
    display: flex;
    justify-content: flex-end;
    gap: 7px;
  }
  .held {
    text-align: right;
  }
  .held > span {
    color: var(--success-text);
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
      grid-template-columns: 28px minmax(0, 1fr) auto 184px 40px 52px;
      column-gap: 12px;
    }
    .others {
      display: none;
    }
  }
  @container rows (max-width: 599px) {
    .row {
      grid-template-columns: 28px minmax(0, 1fr) auto 164px 40px;
    }
    .end {
      display: none;
    }
  }
  @container rows (max-width: 479px) {
    .row {
      grid-template-columns: 28px minmax(0, 1fr) auto 140px;
      column-gap: 10px;
    }
    .held {
      display: none;
    }
  }
</style>
