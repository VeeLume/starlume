<script lang="ts">
  // One row of the Items page: an item, a family of colourways (it opens
  // them below itself, not the side pane), or one colourway of an open
  // family, which names only what sets it apart. The columns are the page's
  // `.cat-grid`, shared with its header row.
  import Chevron from "$lib/components/Chevron.svelte";
  import { lookOf } from "$lib/catalog/look";
  import { fmtN, type CatalogRow } from "$lib/catalog/model";
  import SourceIcons from "./SourceIcons.svelte";

  let { row, selected, held, onclick }: { row: CatalogRow; selected: boolean; held: boolean; onclick: () => void } = $props();

  const look = $derived(lookOf(row.shelf.name));
  const Icon = $derived(look.icon);
  const family = $derived(row.kind === "family");
  const member = $derived(row.kind === "member");
</script>

<button
  type="button"
  class="cat-grid row"
  class:member
  class:on={selected}
  style="--hue: {look.hue}"
  aria-expanded={family ? row.open : undefined}
  aria-pressed={family ? undefined : selected}
  {onclick}
>
  <span>{#if !member}<span class="tile"><Icon size={16} /></span>{/if}</span>
  <span class="cell">
    <span class="name" title={row.title}>{row.title}{#if family}<span class="times" title="{row.members.length} colourways">×{row.members.length}</span>{/if}</span>
    {#if !member && row.item.maker}<small>{row.item.maker}</small>{/if}
  </span>
  <span class="cell stat">
    {#if !member}
      <span title={row.item.stat}>{row.item.stat ?? ""}</span>
      {#if row.item.note}<small title={row.item.note}>{row.item.note}</small>{/if}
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
  <span class="end">{#if family}<Chevron open={row.open} />{/if}</span>
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    width: 100%;
    height: 50px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 65%, transparent);
    cursor: pointer;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .row:focus-visible {
    outline: 2px solid var(--accent);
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
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    box-shadow: inset 2px 0 0 var(--accent);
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
    color: var(--good);
    font-variant-numeric: tabular-nums;
  }
  .end {
    display: flex;
    justify-content: flex-end;
    color: var(--text-dim);
  }
</style>
