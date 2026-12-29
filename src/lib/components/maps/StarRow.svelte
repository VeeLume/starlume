<script lang="ts">
  // A place in the star map's lists; the picked one opens in place, so the
  // list goes on below it.
  import { Button } from "@veelume/ui";
  import type { Service } from "$lib/bindings";
  import { isBody, type Node } from "$lib/maps/star/atlas";
  import { onGround } from "$lib/maps/star/flight";
  import { glyphOf } from "$lib/maps/star/glyphs";
  import { intoOf } from "$lib/maps/star/nav";
  import type { Detail, Fact, Row } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import Glyph from "./Glyph.svelte";
  import PlaceAbout from "./PlaceAbout.svelte";
  import ServiceList from "./ServiceList.svelte";

  let {
    row,
    stop,
    detail = null,
    facts = [],
    offer = null,
    lit = [],
    onpick,
    oninto,
    onfly,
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
    onpick: (n: Node) => void;
    /** Go inside it. */
    oninto?: (n: Node) => void;
    /** Fly there, on its planet or moon. */
    onfly?: (n: Node) => void;
  } = $props();

  const hue = (n: Node) => (isBody(n) || n.kind === "gateway" ? n.hue : "--text-dim");
</script>

<button type="button" class="row" class:open={detail} aria-expanded={!!detail} disabled={!row.node} onclick={() => row.node && onpick(row.node)}>
  {#if stop}<span class="stop">{stop}</span>{:else if row.node}<Glyph id={glyphOf(row.node)} hue={hue(row.node)} />{/if}
  <span class="what">{row.name}{#if row.small}<small>{row.small}</small>{/if}{#if row.has.length && !detail}<span class="short"><ServiceList of={row.has} {lit} short /></span>{/if}</span>
  <span class="value">{row.value}</span>
</button>
{#if detail}
  <div class="detail">
    <PlaceAbout {detail} {facts} {offer} {lit} {onpick} />
    {#if (row.node && (intoOf(row.node) || (onfly && onGround(row.node)))) || detail.through || detail.open}
      <div class="acts">
        {#if row.node && intoOf(row.node)}{@const to = row.node}<Button variant="secondary" onclick={() => oninto?.(to)}>{intoOf(to) === "outside" ? "Look around" : "Floor map"}</Button>{/if}
        {#if row.node && onfly && onGround(row.node)}{@const to = row.node}<Button variant="secondary" onclick={() => onfly(to)}>Fly here</Button>{/if}
        {#if detail.through}{@const to = detail.through}<Button variant="secondary" onclick={() => onpick(to)}>Go to {to.system}</Button>{/if}
        {#if detail.open}{@const to = detail.open}<Button variant="secondary" onclick={() => onpick(to)}>Open {to.name}</Button>{/if}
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
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .row.open {
    border-radius: var(--radius) var(--radius) 0 0;
    background: color-mix(in srgb, var(--primary) 14%, transparent);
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
    background: var(--primary);
    font: 700 11px/1 var(--font-mono);
    color: var(--on-accent);
  }

  .detail {
    margin-bottom: 6px;
    padding: 8px 8px 8px 34px;
    border-radius: 0 0 var(--radius) var(--radius);
    background: color-mix(in srgb, var(--primary) 6%, transparent);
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
