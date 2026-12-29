<script lang="ts">
  // One row of the Items page: an item, a family of colourways (it opens
  // them below itself, not the side pane), or one colourway of an open
  // family, which names only what sets it apart. An item and a colourway end
  // on Plan and Bookmark; a family shows what its closed colourways have.
  // The name is the row's button, stretched under the icons. The columns are
  // the page's `.cat-grid`, shared with its header row.
  import { Bookmark, Target } from "lucide-svelte";
  import Chevron from "$lib/components/Chevron.svelte";
  import { lookOf } from "$lib/catalog/look";
  import { fmtN, type CatalogRow } from "$lib/catalog/model";
  import { plansStore } from "$lib/state/plans.svelte";
  import ItemPlan from "./ItemPlan.svelte";
  import SourceIcons from "./SourceIcons.svelte";

  let {
    row,
    selected,
    held,
    plans,
    onclick,
  }: {
    row: CatalogRow;
    selected: boolean;
    /** What you hold is known: its column shows. */
    held: boolean;
    /** The Plans module is on. */
    plans: boolean;
    onclick: () => void;
  } = $props();

  const look = $derived(lookOf(row.shelf.name));
  const Icon = $derived(look.icon);
  const family = $derived(row.kind === "family");
  const member = $derived(row.kind === "member");
  /** What a family's colourways are in Plans: planned wins over bookmarked. */
  const inPlans = $derived.by(() => {
    if (!family || !plans) return null;
    const own = row.members.flatMap((m) => plansStore.itemOf(m.item.guids) ?? []);
    return own.some((p) => !p.parked) ? "planned" : own.length ? "bookmarked" : null;
  });
</script>

<div class="cat-grid row" class:member class:on={selected} style="--hue: {look.hue}">
  <span>{#if !member}<span class="tile"><Icon size={16} /></span>{/if}</span>
  <span class="cell">
    <button type="button" class="name" data-tip={row.title} aria-expanded={family ? row.open : undefined} aria-pressed={family ? undefined : selected} {onclick}
      >{row.title}{#if family}<span class="times" data-tip="{row.members.length} colourways">×{row.members.length}</span>{/if}</button
    >
    {#if !member && row.item.maker}<small>{row.item.maker}</small>{/if}
  </span>
  <span class="cell stat">
    {#if !member}
      <span data-tip={row.item.stat}>{row.item.stat ?? ""}</span>
      {#if row.item.note}<small data-tip={row.item.note}>{row.item.note}</small>{/if}
    {/if}
  </span>
  <SourceIcons sources={row.sources} />
  <span class="cell right">
    {#if row.price}
      <span>{fmtN(row.price.amount)}</span>
      <small>{row.price.asked ? "player market" : "shop"}</small>
    {/if}
  </span>
  {#if held}<span class="held">{row.held ? fmtN(row.held) : ""}</span>{/if}
  <span class="end">
    {#if family}
      {#if inPlans === "planned"}
        <span class="planned" data-tip="One of its colourways is planned" role="img" aria-label="One of its colourways is planned"><Target size={14} /></span>
      {:else if inPlans}
        <span class="marked" data-tip="One of its colourways is bookmarked" role="img" aria-label="One of its colourways is bookmarked"><Bookmark size={14} fill="currentColor" /></span>
      {/if}
      <Chevron open={row.open} />
    {:else}
      <ItemPlan item={row.item} small />
    {/if}
  </span>
</div>

<style>
  .row {
    position: relative;
    box-sizing: border-box;
    width: 100%;
    height: 50px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 65%, transparent);
    cursor: pointer;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  /* The whole row opens the item; its icons sit above that. */
  .name::after {
    content: "";
    position: absolute;
    inset: 0;
  }
  .name:focus-visible::after {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .row.member {
    height: 42px;
    background: color-mix(in srgb, var(--bg-sunk) 45%, transparent);
  }
  .row.member:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .row.on,
  .row.member.on {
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
    font-size: 0.875rem;
    line-height: 1.25;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .cell > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .name {
    all: unset;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .member .name {
    font-weight: 500;
  }
  .times {
    margin-left: 7px;
    font-family: var(--font-mono);
    font-size: var(--text-small);
    font-weight: 400;
    color: var(--text-dim);
  }
  .right {
    text-align: right;
  }
  .held {
    text-align: right;
    font-size: 0.875rem;
    color: var(--success-text);
    font-variant-numeric: tabular-nums;
  }
  .end {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    color: var(--text-dim);
  }
  .end :global(.pair) {
    position: relative;
    z-index: 1;
  }
  .planned,
  .marked {
    display: grid;
  }
  .planned {
    color: var(--primary-text);
  }
  .marked {
    color: var(--hue-sand);
  }
</style>
