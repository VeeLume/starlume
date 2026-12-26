<script lang="ts">
  // A place in the star map's lists; the picked one opens in place, so the
  // list goes on below it.
  import type { MapSiteView, Service } from "$lib/bindings";
  import { isBody, type Node } from "$lib/maps/star/atlas";
  import { glyphOf } from "$lib/maps/star/glyphs";
  import { LAYER } from "$lib/maps/star/layers";
  import type { Detail, Fact, Row } from "$lib/maps/star/panel";
  import { service, type Offer } from "$lib/maps/star/services";
  import Glyph from "./Glyph.svelte";
  import ServiceList from "./ServiceList.svelte";

  let {
    row,
    stop,
    detail = null,
    facts = [],
    offer = null,
    lit = [],
    plan = null,
    onpick,
    onplan,
  }: {
    row: Omit<Row, "node"> & { node: Node | null };
    /** Its number on the trip, instead of a symbol. */
    stop?: number;
    /** Opened: what there is to say about it. */
    detail?: Detail | null;
    facts?: Fact[];
    /** What one can get done there. */
    offer?: Offer | null;
    /** The services the map shows. */
    lit?: Service[];
    /** Its (first) floor plan. */
    plan?: MapSiteView | null;
    onpick: (n: Node) => void;
    onplan?: (site: MapSiteView) => void;
  } = $props();

  const figures = $derived([...(detail?.figures ?? []), ...(offer?.pads ? [{ value: offer.pads, label: "landing pads" }] : [])]);
  const hue = (n: Node) => (isBody(n) || n.kind === "gateway" ? n.hue : "--text-dim");
</script>

<button type="button" class="row" class:open={detail} aria-expanded={!!detail} disabled={!row.node} onclick={() => row.node && onpick(row.node)}>
  {#if stop}<span class="stop">{stop}</span>{:else if row.node}<Glyph id={glyphOf(row.node)} hue={hue(row.node)} />{/if}
  <span class="what">{row.name}{#if row.small}<small>{row.small}</small>{/if}{#if row.has.length && !detail}<span class="short"><ServiceList of={row.has} {lit} short /></span>{/if}</span>
  <span class="value">{row.value}</span>
</button>
{#if detail}
  <div class="detail">
    {#if detail.line}<p>{detail.line}</p>{/if}
    {#if figures.length}
      <div class="figs">
        {#each figures as f (f.label)}<div><b>{f.value}</b><span>{f.label}</span></div>{/each}
      </div>
    {/if}
    {#each facts as f (f.layer)}
      <div class="fact" style="--hue: var({LAYER[f.layer].hue})">
        <i></i><span class="what">{f.name}<small>{f.small}</small></span><span class="value">{f.value}</span>
      </div>
    {/each}
    {#if offer?.has.length}<div class="has"><ServiceList of={offer.has} {lit} /></div>{/if}
    {#if offer?.shops.length}
      <h4>Shops<span title="Reported by players on uexcorp.space">UEX</span></h4>
      <dl>
        {#each offer.shops as s (s.kind)}<dt class:lit={lit.includes(s.kind)}>{service(s.kind).name}</dt><dd>{s.names.join(", ")}</dd>{/each}
      </dl>
    {/if}
    {#if detail.near.length}
      <h4>Closest places</h4>
      {#each detail.near as n (n.node.id)}
        <button type="button" class="row close" onclick={() => onpick(n.node)}>
          <Glyph id={glyphOf(n.node)} /><span class="what">{n.node.name}</span><span class="value">{n.value}</span>
        </button>
      {/each}
    {/if}
    {#if plan || detail.through || detail.open}
      <div class="acts">
        {#if plan}<button type="button" class="btn" onclick={() => onplan?.(plan)}>Floor map</button>{/if}
        {#if detail.through}{@const to = detail.through}<button type="button" class="btn" onclick={() => onpick(to)}>Go to {to.system}</button>{/if}
        {#if detail.open}{@const to = detail.open}<button type="button" class="btn" onclick={() => onpick(to)}>Open {to.name}</button>{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 32px;
    padding: 5px 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text);
    cursor: pointer;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .row:disabled {
    cursor: default;
    background: none;
  }
  .row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .row.open {
    border-radius: var(--radius) var(--radius) 0 0;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--text-strong);
  }
  .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .short {
    display: block;
    padding: 4px 0 2px;
  }
  .value {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text-dim);
  }
  .stop {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 999px;
    background: var(--accent);
    font: 700 11px/1 var(--font-mono);
    color: var(--on-accent);
  }

  .detail {
    margin-bottom: 6px;
    padding: 8px 8px 8px 34px;
    border-radius: 0 0 var(--radius) var(--radius);
    background: color-mix(in srgb, var(--accent) 6%, transparent);
  }
  p {
    margin: 0 0 6px;
    font-size: 0.8rem;
    color: var(--text);
  }
  .figs {
    display: flex;
    gap: 22px;
    padding-bottom: 6px;
  }
  .figs div {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .figs b {
    font-size: 0.92rem;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text-strong);
  }
  .figs span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .fact {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    font-size: 0.84rem;
  }
  .fact i {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--hue) 75%, var(--bg-sunk));
  }
  .has {
    padding: 4px 0 8px;
  }
  dl {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr);
    gap: 4px 10px;
    margin: 0 0 8px;
    font-size: 0.8rem;
    line-height: 1.35;
  }
  dt {
    color: var(--text);
  }
  .lit {
    color: var(--hue-apricot);
  }
  dd {
    margin: 0;
    color: var(--text-dim);
  }
  h4 {
    display: flex;
    justify-content: space-between;
    margin: 6px 0 4px;
    font-family: var(--font-body);
    font-size: 0.75rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-dim);
  }
  .row.close {
    width: calc(100% + 8px);
    margin-left: -8px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .detail > :global(* + .acts) {
    margin-top: 6px;
  }
</style>
