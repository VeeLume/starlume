<script lang="ts">
  // The panel over a floor plan (UX board "Map"): what there is to find,
  // floor by floor, with the way back to the star map on top, where that has
  // its own way up.
  import type { MapSiteView, PlaceMap } from "$lib/bindings";
  import { LOOK } from "$lib/maps/look";
  import type { Spot, Storey } from "$lib/maps/model";

  let {
    site,
    map,
    floors,
    floor,
    spots,
    sel,
    up,
    onback,
    onpick,
  }: {
    site: MapSiteView;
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
  } = $props();

  const sections = $derived(
    floors.map((f) => ({ floor: f, rows: spots.filter((s) => s.floor === f.index) })).filter((s) => s.rows.length),
  );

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

<aside class="pane" data-panel aria-label={site.name}>
  <nav class="trail" aria-label="Up from here">
    <button type="button" class="up" onclick={onback}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 18-6-6 6-6" /></svg>{up}
    </button>
  </nav>
  <header>
    <h2>{site.name}</h2>
    <p>{site.part ?? site.near}</p>
  </header>
  {#if map}
    <div class="figs">
      <div><b>{map.floors.length}</b><span>{map.floors.length === 1 ? "floor" : "floors"}</span></div>
      <div><b>{spots.length}</b><span>{spots.length === 1 ? "place to find" : "places to find"}</span></div>
    </div>
  {/if}
  <div class="scroll" bind:this={list}>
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
  </div>
</aside>

<style>
  .pane {
    position: absolute;
    top: 12px;
    right: 12px;
    bottom: 12px;
    z-index: 5;
    display: flex;
    flex-direction: column;
    width: 320px;
    box-sizing: border-box;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    cursor: auto;
  }
  .trail {
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  .up {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 8px 0 4px;
    border-radius: var(--radius-chip);
    font-size: 0.84rem;
    color: var(--text-dim);
    cursor: pointer;
  }
  .up:hover {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
  }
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
  .up svg {
    width: 14px;
    height: 14px;
  }
  header {
    padding: 14px 16px 12px;
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.25rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  header p {
    margin: 3px 0 0;
    font-size: 0.8rem;
    color: var(--text-dim);
  }
  .figs {
    display: flex;
    gap: 22px;
    padding: 0 16px 14px;
    border-bottom: 1px solid var(--border);
  }
  .figs div {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .figs b {
    font-size: 1.05rem;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    color: var(--text-strong);
  }
  .figs span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  section {
    padding: 12px 8px 8px;
    border-bottom: 1px solid var(--border-soft);
  }
  section:last-child {
    border-bottom: 0;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    margin: 0 8px 4px;
    font-family: var(--font-body);
    font-size: 0.8rem;
    font-weight: var(--weight-semibold);
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-strong);
  }
  h3 span {
    font-weight: normal;
    color: var(--text-dim);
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
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--text-strong);
  }
  .row:focus-visible,
  .up:focus-visible {
    outline: 2px solid var(--accent);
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
