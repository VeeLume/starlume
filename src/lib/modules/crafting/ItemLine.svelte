<script lang="ts">
  // An item in the list: what it is, what stands between you and crafting it,
  // how much of it is yours, and the time. One you have no blueprint of is
  // quieter.
  import { Bookmark, Target } from "lucide-svelte";
  import { makerOf, partText, sayOf, type PlacedItem } from "./browse";
  import { lookOf } from "./look";
  import { classText, fmtTime } from "./model";

  let {
    item,
    selected,
    under,
    onclick,
  }: {
    item: PlacedItem;
    selected: boolean;
    /** The heading above says its part already. */
    under: boolean;
    onclick: () => void;
  } = $props();

  const look = $derived(lookOf(item.kind));
  const Icon = $derived(look.icon);
  const first = $derived(item.families[0].variants[0]);
  const facts = $derived([under ? "" : partText(item), classText(first), makerOf(first)].filter(Boolean));
  const more = $derived(item.set ? (item.colours > 1 ? `${item.colours} colours` : "") : item.blueprints > 1 ? `${item.blueprints} variants` : "");
  const { say, under: about } = $derived(sayOf(item));
  /** Which pieces of a set you have a blueprint of, not in how many colours. */
  const owned = $derived(new Set(item.ownedPieces));
</script>

<button type="button" class="item" class:on={selected} class:shut={!item.owned} data-open aria-pressed={selected} {onclick}>
  <span class="tile" style:--hue={look.hue} data-tip={item.kind} role="img" aria-label={item.kind}><Icon size={15} /></span>
  <span class="cell">
    <span class="title">
      <b>{item.title}</b>
      {#if more}<small>{more}</small>{/if}
      {#if item.mark === "planned"}<span class="mark" data-tip="In your plans" role="img" aria-label="In your plans"><Target size={13} /></span>
      {:else if item.mark}<span class="mark" data-tip="Bookmarked in Plans" role="img" aria-label="Bookmarked in Plans"><Bookmark size={13} /></span>{/if}
    </span>
    <small class="facts">
      {#if item.set}
        {#each item.pieces as p (p.name)}<span class:yours={owned.has(p.name)}>{p.name}</span>{/each}
      {:else}
        {#each facts as f (f)}<span>{f}</span>{/each}
      {/if}
    </small>
  </span>
  <span class="cell">
    <span class="say" class:ready={item.stage === "ready"} class:short={item.lacks.length > 0} data-tip={item.lacks.length > 2 ? item.lacks.join(", ") : undefined}>{say}</span>
    <small>{about}</small>
  </span>
  <span class="cell own">
    {#if item.owned}<span>{item.blueprints === 1 ? "Yours" : `${item.owned} of ${item.blueprints}`}</span>{#if item.blueprints > 1}<small>yours</small>{/if}{/if}
  </span>
  <span class="time">{fmtTime(item.lead.variants[0].craftSeconds)}</span>
</button>

<style>
  .item {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) 176px 64px 48px;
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
    cursor: pointer;
  }
  .item:hover {
    background: var(--secondary);
  }
  .item.on {
    background: var(--accent);
  }
  .item:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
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
  .cell {
    min-width: 0;
  }
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell > .title {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .title b {
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: var(--weight-semibold);
  }
  .title small {
    flex: none;
  }
  .mark {
    flex: none;
    align-self: center;
    color: var(--primary-text);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .facts span {
    margin-right: 12px;
  }
  .yours,
  .ready {
    color: var(--success-text);
  }
  .short {
    color: var(--warning-text);
  }
  .time {
    text-align: right;
  }
  .shut b,
  .shut .say,
  .shut .time {
    font-weight: 400;
    color: var(--text-dim);
  }
  .shut .tile {
    filter: saturate(0.25);
    opacity: 0.7;
  }
  @container rows (max-width: 619px) {
    .item {
      grid-template-columns: 28px minmax(0, 1fr) 150px 48px;
      column-gap: 12px;
    }
    .own {
      display: none;
    }
  }
  @container rows (max-width: 439px) {
    .item {
      grid-template-columns: 28px minmax(0, 1fr) 132px;
    }
    .time {
      display: none;
    }
  }
</style>
