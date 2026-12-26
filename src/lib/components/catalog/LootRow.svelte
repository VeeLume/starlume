<script lang="ts">
  // One kind of site an item drops at, led by the box most likely to hold it
  // (board "Item Catalog, pass 4"). It opens on every box there that can,
  // then on the places.
  import Chevron from "$lib/components/Chevron.svelte";
  import type { CatalogBoxView, CatalogLootView } from "$lib/bindings";
  import { boxCount, boxName, fmtChance, fmtChances, isEstimate, plural, spotCount, spotNames } from "$lib/catalog/model";
  import BoxPicture from "./BoxPicture.svelte";

  let { site, best = false }: { site: CatalogLootView; best?: boolean } = $props();

  let open = $state(false);
  const lead = $derived(site.boxes[0]);
  const where = $derived(site.places > 1 ? `${plural(site.places, "place")} ${site.onBody ? "on" : "in"} ${site.at}` : site.at === site.name ? "" : site.at);
</script>

{#snippet chance(b: CatalogBoxView)}{fmtChances(b.low, b.high)}{/snippet}

<div class="site">
  <button type="button" class:best aria-expanded={open} onclick={() => (open = !open)}>
    <span class="thumb"><BoxPicture box={lead} /></span>
    <span class="text">
      <span class="name"><span title={site.name}>{site.name}</span><Chevron {open} /></span>
      {#if where}<small>{where}</small>{/if}
      <small>{boxName(lead)}</small>
    </span>
    <span class="figure">
      <b>{@render chance(lead)}</b>
      <small>{boxCount(lead, site.places)}</small>
    </span>
  </button>
  {#if open}
    <div class="inside">
      <ul class="boxes">
        {#each site.boxes as b, i (i)}
          <li>
            <span class="large"><BoxPicture box={b} /></span>
            <b>{@render chance(b)}</b>
            <span>{boxName(b)}</span>
            <small>{spotCount(b)}</small>
            {#if isEstimate(b)}<small>{boxCount(b, site.places)}</small>{/if}
          </li>
        {/each}
      </ul>
      {#if site.spots.length}
        <div class="places">
          {#each site.spots as s, i (i)}
            <div>
              <span>{s.at}<small>{spotNames(s.names, s.unmarked)}</small></span>
              <b>{fmtChance(s.chance)}</b>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .site + :global(.site) {
    border-top: 1px solid color-mix(in srgb, var(--border) 45%, transparent);
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    width: 100%;
    min-height: 54px;
    padding: 5px 0;
    font-size: 0.84rem;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .thumb {
    width: 52px;
    height: 42px;
  }
  .text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    font-weight: 500;
    color: var(--text);
  }
  .name > span,
  .text small {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name :global(.chev) {
    color: var(--text-dim);
  }
  button:hover .name {
    color: var(--accent);
  }
  small {
    font-size: 0.75rem;
    line-height: 1.35;
    color: var(--text-dim);
  }
  .figure {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1px;
    white-space: nowrap;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  b {
    font-weight: 500;
  }
  .best .figure b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .inside {
    margin: 2px 0 10px;
    padding: 10px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg-sunk) 55%, transparent);
  }
  .boxes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .boxes li {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    font-size: 0.78rem;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .boxes b {
    font-size: 0.92rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .large {
    height: 72px;
    margin-bottom: 4px;
  }
  .places {
    margin-top: 10px;
    padding-top: 6px;
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }
  .places > div {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    padding: 4px 0;
    font-size: 0.8rem;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .places small {
    display: block;
    line-height: 1.45;
  }
  .places b {
    font-weight: 400;
  }
</style>
