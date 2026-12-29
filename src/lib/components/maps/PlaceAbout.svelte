<script lang="ts">
  // What there is to say about a place: where it is, what one can get done
  // there, and what is close by.
  import type { Service } from "$lib/bindings";
  import type { Node } from "$lib/maps/star/atlas";
  import { glyphOf } from "$lib/maps/star/glyphs";
  import { LAYER } from "$lib/maps/star/layers";
  import type { Detail, Fact } from "$lib/maps/star/panel";
  import { service, type Offer } from "$lib/maps/star/services";
  import Glyph from "./Glyph.svelte";
  import ServiceList from "./ServiceList.svelte";

  let {
    detail,
    facts,
    offer,
    lit,
    onpick,
  }: {
    detail: Detail;
    facts: Fact[];
    /** What one can get done there. */
    offer: Offer | null;
    /** The services the map shows. */
    lit: Service[];
    onpick: (n: Node) => void;
  } = $props();

  const figures = $derived([...detail.figures, ...(offer?.pads ? [{ value: offer.pads, label: "landing pads" }] : [])]);
</script>

{#if detail.line}<p>{detail.line}</p>{/if}
{#if figures.length}
  <div class="figs">
    {#each figures as f (f.label)}<div><b>{f.value}</b><span>{f.label}</span></div>{/each}
  </div>
{/if}
{#each facts as f, i (i)}
  <div class="fact" style="--hue: var({LAYER[f.layer].hue})">
    <i></i><span class="what">{f.name}<small>{f.small}</small></span><span class="value">{f.value}</span>
  </div>
{/each}
{#if offer?.has.length}<div class="has"><ServiceList of={offer.has} {lit} /></div>{/if}
{#if offer?.shops.length}
  <h4>Shops<span data-tip="Reported by players on uexcorp.space">UEX</span></h4>
  <dl>
    {#each offer.shops as s (s.kind)}<dt class:lit={lit.includes(s.kind)}>{service(s.kind).name}</dt><dd>{s.names.join(", ")}</dd>{/each}
  </dl>
{/if}
{#if detail.near.length}
  <h4>Closest places</h4>
  {#each detail.near as n (n.node.id)}
    <button type="button" class="close" onclick={() => onpick(n.node)}>
      <Glyph id={glyphOf(n.node)} /><span class="what">{n.node.name}</span><span class="value">{n.value}</span>
    </button>
  {/each}
{/if}

<style>
  p {
    margin: 0 0 6px;
    font-size: 0.8rem;
    color: var(--text);
  }
  .figs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 22px;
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
    white-space: nowrap;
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
  .close {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    width: calc(100% + 8px);
    min-height: 32px;
    margin-left: -8px;
    padding: 5px 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text);
    cursor: pointer;
  }
  .close:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .close:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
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
  .value {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text-dim);
  }
</style>
