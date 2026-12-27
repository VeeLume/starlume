<script lang="ts">
  // A place from outside, over the star map: the hologram with where one
  // lands and the ways in, and the panel that lists the same.
  import { untrack } from "svelte";
  import { Loading } from "@veelume/ui";
  import type { MapSiteView, Service } from "$lib/bindings";
  import { marksOf, rowsOf } from "$lib/maps/outside/model";
  import { shortName, upOf, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { LAYER } from "$lib/maps/star/layers";
  import { home, type At } from "$lib/maps/star/nav";
  import { detailOf, roleOf, type Fact } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import type { MapUrl } from "$lib/maps/url";
  import { dataStore } from "$lib/state/data.svelte";
  import { loadOutside, mapStore } from "$lib/state/maps.svelte";
  import MapPane from "./MapPane.svelte";
  import OutsideStage from "./OutsideStage.svelte";
  import PlaceAbout from "./PlaceAbout.svelte";
  import SpotMark from "./SpotMark.svelte";

  let {
    url,
    channel,
    atlas,
    node,
    about,
    here,
    onleave,
    ongo,
    onpick,
    onopen,
  }: {
    url: MapUrl;
    channel: string;
    atlas: Atlas;
    node: Node;
    /** What the map knows of it. */
    about: { facts: Fact[]; offer: Offer; lit: Service[] };
    here: Node | null;
    /** Back to the star map as it was. */
    onleave: () => void;
    ongo: (to: At) => void;
    onpick: (n: Node) => void;
    /** Open a floor plan. */
    onopen: (site: MapSiteView) => void;
  } = $props();

  // The statuses count too: a new build under the same channel is a new map.
  $effect(() => {
    void dataStore.statuses;
    const [c, id] = [channel, node.id];
    untrack(() => void loadOutside(c, id));
  });
  const outside = $derived(mapStore.outside(node.id));
  const marks = $derived(outside ? marksOf(outside.spots, mapStore.sites) : []);
  const rows = $derived(rowsOf(marks));
  /** Its pads are in that list already. */
  const offer = $derived({ ...about.offer, pads: rows.length ? "" : about.offer.pads });
  /** Known before the place is read. */
  const plans = $derived(mapStore.sites.filter((s) => node.maps.includes(s.id)));

  const sel = $derived(url.values.sel);
  let stage = $state<OutsideStage>();
  /** Looked at one after the other. */
  let turn = 0;
  let over = $state("");
  function show(row: string) {
    const of = marks.filter((m) => m.row === row);
    turn = row === sel ? turn + 1 : 0;
    if (row !== sel) url.set("sel", row);
    stage?.goTo(of[turn % of.length]);
  }

  const detail = $derived(detailOf(atlas, node, node.up ?? "", here));
  const body = $derived(upOf(atlas, node));
  const crumbs = $derived([
    { name: node.system, go: () => ongo(home(node.system)) },
    ...(body ? [{ name: body.name, go: () => ongo({ ...home(node.system), sel: body.id }) }] : []),
  ]);
  const through = $derived(detail.through);
</script>

<div class="around">
  {#if outside}
    <OutsideStage bind:this={stage} {outside} {marks} {sel} {over} covered={344} {onleave} {onopen} onpick={show} />
  {:else}
    <div class="empty">
      {#if mapStore.outsideError}
        <p class="error">{mapStore.outsideError}</p>
        <button type="button" class="btn" onclick={() => loadOutside(channel, node.id)}>Try again</button>
      {:else}
        <Loading label="Reading {shortName(node)}" detail="It is made from your game files once per patch, in about ten seconds." />
      {/if}
    </div>
  {/if}
  <MapPane title={shortName(node)} sub={roleOf(atlas, node)} {crumbs}>
    {#if plans.length}
      <section>
        <h3>Inside</h3>
        {#each plans as s (s.id)}
          <button type="button" class="row" onclick={() => onopen(s)} onpointerenter={() => (over = s.id)} onpointerleave={() => (over = "")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER.floors.icon} /></svg>
            <span>{s.part ?? s.name}</span>
          </button>
        {/each}
      </section>
    {/if}
    {#if rows.length}
      <section>
        <h3>Landing</h3>
        {#each rows as r (r.id)}
          <button type="button" class="row" class:on={r.id === sel} aria-pressed={r.id === sel} onclick={() => show(r.id)} onpointerenter={() => (over = r.id)} onpointerleave={() => (over = "")}>
            <SpotMark kind={r.kind} short={r.short} /><span>{r.name}</span><span class="n">{r.n}</span>
          </button>
        {/each}
      </section>
    {/if}
    <section class="about">
      <h3>About</h3>
      <div>
        <PlaceAbout {detail} {...about} {offer} {onpick} />
        {#if through}<button type="button" class="btn" onclick={() => onpick(through)}>Go to {through.system}</button>{/if}
      </div>
    </section>
  </MapPane>
</div>

<style>
  .around {
    position: absolute;
    inset: 0;
    z-index: 10;
    background: var(--bg-sunk);
    animation: come 0.35s ease-out;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .around {
      animation: none;
    }
  }
  .empty {
    display: grid;
    place-content: center;
    justify-items: center;
    height: 100%;
    margin-right: 344px;
    color: var(--text-dim);
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    padding: 5px 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text);
    cursor: pointer;
  }
  .row > :global(:first-child) {
    justify-self: center;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .row.on {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--text-strong);
  }
  .row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .n {
    font-variant-numeric: tabular-nums;
    color: var(--text-dim);
  }
  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: color-mix(in srgb, var(--accent) 70%, var(--text));
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .about > div {
    padding: 0 8px 4px;
  }
</style>
