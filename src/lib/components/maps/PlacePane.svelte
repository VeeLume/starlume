<script lang="ts">
  // The panel of a place seen in 3D: the floor plans inside, where one lands,
  // and what the map knows of it.
  import { Button } from "@veelume/ui";
  import type { MapSiteView, Service } from "$lib/bindings";
  import { rowsOf, type OutsideMark } from "$lib/maps/outside/model";
  import { shortName, upOf, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { onGround } from "$lib/maps/star/flight";
  import { LAYER } from "$lib/maps/star/layers";
  import { home, type At } from "$lib/maps/star/nav";
  import { detailOf, roleOf, type Fact } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import { mapStore } from "$lib/state/maps.svelte";
  import MapPane from "./MapPane.svelte";
  import PlaceAbout from "./PlaceAbout.svelte";
  import SpotMark from "./SpotMark.svelte";

  let {
    atlas,
    node,
    marks,
    about,
    here,
    now,
    sel,
    over = $bindable(""),
    onshow,
    ongo,
    onpick,
    onopen,
    onfly,
  }: {
    atlas: Atlas;
    node: Node;
    marks: OutsideMark[];
    /** What the map knows of it. */
    about: { facts: Fact[]; offer: Offer; lit: Service[] };
    here: Node | null;
    /** Unix ms. */
    now: number;
    /** The picked row, and the one pointed at. */
    sel: string;
    over?: string;
    onshow: (row: string) => void;
    ongo: (to: At) => void;
    onpick: (n: Node) => void;
    /** Open a floor plan. */
    onopen: (site: MapSiteView) => void;
    /** Fly there, where it stands on the ground of a planet or moon. */
    onfly?: (n: Node) => void;
  } = $props();

  const rows = $derived(rowsOf(marks));
  /** Its pads are in that list already. */
  const offer = $derived({ ...about.offer, pads: rows.length ? "" : about.offer.pads });
  /** Known before the place is read. */
  const plans = $derived(mapStore.sites.filter((s) => node.maps.includes(s.id)));

  const detail = $derived(detailOf(atlas, node, node.up ?? "", here, now));
  const body = $derived(upOf(atlas, node));
  const crumbs = $derived([
    { name: node.system, go: () => ongo(home(node.system)) },
    ...(body ? [{ name: body.name, go: () => ongo({ ...home(node.system), sel: body.id }) }] : []),
  ]);
  const through = $derived(detail.through);
</script>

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
        <button type="button" class="row" class:on={r.id === sel} aria-pressed={r.id === sel} onclick={() => onshow(r.id)} onpointerenter={() => (over = r.id)} onpointerleave={() => (over = "")}>
          <SpotMark kind={r.kind} short={r.short} /><span>{r.name}</span><span class="n">{r.n}</span>
        </button>
      {/each}
    </section>
  {/if}
  <section class="about">
    <h3>About</h3>
    <div>
      <PlaceAbout {detail} {...about} {offer} {onpick} />
      {#if onfly && onGround(node)}<Button variant="secondary" onclick={() => onfly(node)}>Fly here</Button>{/if}
      {#if through}<Button variant="secondary" onclick={() => onpick(through)}>Go to {through.system}</Button>{/if}
    </div>
  </section>
</MapPane>

<style>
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
    background: color-mix(in srgb, var(--primary) 14%, transparent);
    color: var(--text-strong);
  }
  .row:focus-visible {
    outline: 2px solid var(--primary);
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
    stroke: color-mix(in srgb, var(--primary) 70%, var(--text));
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .about > div {
    padding: 0 8px 4px;
  }
</style>
