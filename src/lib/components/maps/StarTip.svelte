<script lang="ts">
  // What a place on the star map is, in short, while the pointer is on it: a
  // box beside it that takes no pointer itself. Looks like the graphs' tip.
  import type { Service } from "$lib/bindings";
  import { OUTPOST } from "$lib/maps/star/glyphs";
  import { LAYER } from "$lib/maps/star/layers";
  import type { Tip } from "$lib/maps/star/panel";
  import Glyph from "./Glyph.svelte";
  import ServiceList from "./ServiceList.svelte";

  let {
    tip,
    lit,
    around,
    room,
  }: {
    tip: Tip;
    /** The services the map shows. */
    lit: Service[];
    /** What it stays off: the place with its name and marks, px. */
    around: [number, number, number, number];
    /** Where it may lie, px. */
    room: [number, number, number, number];
  } = $props();

  const GAP = 10;
  let width = $state(0);
  let height = $state(0);
  const left = $derived(Math.max(room[0], Math.min((around[0] + around[2] - width) / 2, room[2] - width)));
  // Below it, or above where that would leave the map.
  const top = $derived(around[3] + GAP + height > room[3] ? Math.max(room[1], around[1] - GAP - height) : around[3] + GAP);
</script>

<div class="tip" aria-hidden="true" bind:offsetWidth={width} bind:offsetHeight={height} style="left: {left.toFixed(1)}px; top: {top.toFixed(1)}px">
  <b>{tip.title}</b>
  <p>{tip.sub}</p>
  {#if tip.figures.length}
    <div class="figs">
      {#each tip.figures as f (f.label)}<div><strong>{f.value}</strong><span>{f.label}</span></div>{/each}
    </div>
  {/if}
  {#each tip.offers as o (o.title)}
    <div class="part">
      {#if o.title}<h4>{o.title}</h4>{/if}
      <ServiceList of={o.of} {lit} />
    </div>
  {/each}
  {#if tip.kinds.length}
    <div class="part kinds">
      {#each tip.kinds as k (k.kind)}<Glyph id={k.kind} /><span>{k.n === 1 ? OUTPOST[k.kind].one : OUTPOST[k.kind].many}</span><em>{k.n}</em>{/each}
    </div>
  {/if}
  {#if tip.facts.length}
    <ul class="part">
      {#each tip.facts as f, i (i)}
        <li style="--hue: var({LAYER[f.layer].hue})"><i></i><span>{f.name}{#if f.small}<small>{f.small}</small>{/if}</span><em>{f.value}</em></li>
      {/each}
      {#if tip.more}<li class="more">{tip.more} more</li>{/if}
    </ul>
  {/if}
</div>

<style>
  .tip {
    position: absolute;
    z-index: 7;
    box-sizing: border-box;
    width: max-content;
    min-width: 150px;
    max-width: 270px;
    padding: 9px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md, 8px);
    background: var(--bg-raised);
    box-shadow: var(--shadow-toast);
    font-size: 0.8rem;
    line-height: 1.35;
    color: var(--text-dim);
    pointer-events: none;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  p {
    margin: 0;
  }
  .figs {
    display: flex;
    gap: 18px;
    margin-top: 7px;
  }
  .figs div {
    display: flex;
    flex-direction: column;
  }
  strong {
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .figs span,
  small {
    font-size: 0.75rem;
  }
  .part {
    margin: 8px 0 0;
    padding: 8px 0 0;
    border-top: 1px solid var(--border);
  }
  h4 {
    margin: 0 0 5px;
    font-family: var(--font-body);
    font-size: 0.75rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-dim);
  }
  .kinds {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 4px 9px;
    color: var(--text);
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 5px;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 8px;
  }
  li > span {
    color: var(--text);
  }
  small {
    display: block;
    color: var(--text-dim);
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--hue) 75%, var(--bg-sunk));
  }
  em {
    font-style: normal;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .more {
    display: block;
    padding-left: 16px;
  }
</style>
