<script lang="ts">
  // The panel over a floor plan (UX board "Map"): what there is to find,
  // floor by floor, with the way back to the star map on top, where that has
  // its own way up.
  import type { MapSiteView, PlaceMap } from "$lib/bindings";
  import { LOOK } from "$lib/maps/look";
  import { LAYER } from "$lib/maps/star/layers";
  import type { Spot, Storey } from "$lib/maps/model";
  import MapPane from "./MapPane.svelte";

  let {
    site,
    parts,
    map,
    floors,
    floor,
    spots,
    sel,
    up,
    onback,
    onpick,
    onopen,
  }: {
    site: MapSiteView;
    /** All of this place that has a plan of its own. */
    parts: MapSiteView[];
    map: PlaceMap | undefined;
    floors: Storey[];
    /** The open floor's index. */
    floor: number;
    /** What the page's type and search leave of the opened place. */
    spots: Spot[];
    sel: string;
    /** Where going back leads. */
    up: string;
    onback: () => void;
    onpick: (id: string) => void;
    onopen: (site: MapSiteView) => void;
  } = $props();

  const sections = $derived(
    floors.map((f) => ({ floor: f, rows: spots.filter((s) => s.floor === f.index) })).filter((s) => s.rows.length),
  );

  const count = (n: number, one: string, many: string) => ({ value: String(n), label: n === 1 ? one : many });
  const figures = $derived(map ? [count(map.floors.length, "floor", "floors"), count(spots.length, "place to find", "places to find")] : []);

  // The open floor's rows come to the top of the list, a picked one into
  // view, however it was picked.
  let list = $state<HTMLDivElement>();
  $effect(() => {
    void sections;
    const at = list?.querySelector<HTMLElement>(`[data-floor="${floor}"]`);
    if (list && at) list.scrollTop = at.offsetTop - list.offsetTop;
  });
  $effect(() => {
    void [sel, floor, sections];
    list?.querySelector(".row.on")?.scrollIntoView({ block: "nearest" });
  });
</script>

{#snippet inside()}
  <section>
    <h3>Inside</h3>
    {#each parts as s (s.id)}
      <button type="button" class="row" class:on={s === site} aria-pressed={s === site} style="--hue: var(--primary)" onclick={() => onopen(s)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER.floors.icon} /></svg>
        <span class="what">{s.part ?? s.name}</span>
      </button>
    {/each}
  </section>
{/snippet}

<MapPane title={site.name} sub={site.part ?? site.near} crumbs={[{ name: up, go: onback }]} {figures} bind:scroll={list} top={parts.length > 1 ? inside : undefined}>
  {#each sections as { floor: f, rows } (f.index)}
    <section data-floor={f.index}>
      <h3>{f.name}{#if f.part}<span>Area {f.part + 1}</span>{/if}</h3>
      {#each rows as s (s.id)}
        <button type="button" class="row" class:on={s.id === sel} aria-pressed={s.id === sel} style="--hue: var({LOOK[s.kind].hue})" onclick={() => onpick(s.id)}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LOOK[s.kind].icon} /></svg>
          <span class="what">{s.name}</span>
        </button>
      {/each}
    </section>
  {:else}
    {#if map}<p class="none">Nothing matches.</p>{/if}
  {/each}
</MapPane>

<style>
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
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
  .row svg {
    color: color-mix(in srgb, var(--hue) 70%, var(--text));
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
  .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    margin: 0;
    padding: 20px 16px;
    font-size: 0.84rem;
    color: var(--text-dim);
  }
</style>
