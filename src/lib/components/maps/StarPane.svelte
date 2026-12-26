<script lang="ts">
  // The panel over the star map: where one is, with the way up and the next
  // planet always in the same spot, what the map's layers show around here,
  // and what there is to go to.
  import { untrack } from "svelte";
  import type { MapSiteView, OutpostKind, Service } from "$lib/bindings";
  import type { Atlas, Node } from "$lib/maps/star/atlas";
  import { OUTPOST } from "$lib/maps/star/glyphs";
  import { LAYER, type Stop } from "$lib/maps/star/layers";
  import { TRIP, beside, type At } from "$lib/maps/star/nav";
  import { FEW, detailOf, type Fact, type Panel, type Row } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import Glyph from "./Glyph.svelte";
  import LayerTag from "./LayerTag.svelte";
  import StarRow from "./StarRow.svelte";

  let {
    atlas,
    panel,
    stops,
    sel,
    here,
    kind,
    facts,
    offer,
    lit,
    sites,
    onpick,
    onfind,
    ongo,
    onhop,
    onkind,
    onplan,
    onsurface,
  }: {
    atlas: Atlas;
    panel: Panel;
    /** The trip's, where the panel shows it. */
    stops: Stop[];
    sel: string;
    here: Node | null;
    kind: OutpostKind | "";
    facts: (n: Node) => Fact[];
    offer: (n: Node) => Offer;
    /** The services the map shows. */
    lit: Service[];
    sites: MapSiteView[];
    /** A row of this list. */
    onpick: (n: Node) => void;
    /** A place that is in none of its lists. */
    onfind: (n: Node) => void;
    ongo: (to: At) => void;
    /** The planet or moon before or after. */
    onhop: (n: Node) => void;
    onkind: (k: OutpostKind) => void;
    onplan: (site: MapSiteView) => void;
    onsurface: () => void;
  } = $props();

  const next = $derived(panel.body && beside(atlas.systems.get(panel.body.system)!, panel.body));
  const about = $derived(panel.body ? facts(panel.body) : []);
  const planOf = (n: Node) => sites.find((s) => n.maps.includes(s.id)) ?? null;
  const opened = (r: { node: Node | null }) => (r.node && r.node.id === sel && r.node !== panel.body ? r.node : null);

  // A list keeps what was unfolded and where it was scrolled to.
  let scroll = $state<HTMLDivElement>();
  let unfolded = $state.raw<ReadonlySet<string>>(new Set());
  const tops = new Map<string, number>();
  $effect(() => {
    const key = panel.key;
    untrack(() => scroll?.scrollTo({ top: tops.get(key) ?? 0 }));
    // Taken before the next list is in it.
    return () => void (scroll && tops.set(key, last));
  });
  let last = 0;
  const shownOf = (id: string, rows: Row[], few: number) =>
    unfolded.has(`${panel.key}|${id}`) || rows.slice(few).some((r) => r.node.id === sel) ? rows : rows.slice(0, few);
  /** What a layer found stays open from place to place. */
  let finds = $state.raw<ReadonlySet<string>>(new Set());
  const flip = (id: string) => (finds = new Set(finds.has(id) ? [...finds].filter((x) => x !== id) : [...finds, id]));
  const listed = $derived(new Set(panel.sections.flatMap((s) => s.rows.map((r) => r.node.id))));
  const seek = (n: Node) => (listed.has(n.id) ? onpick(n) : onfind(n));
  const unfold = (id: string) => (unfolded = new Set([...unfolded, `${panel.key}|${id}`]));
  // A picked place comes into view, however it was picked.
  $effect(() => {
    void [sel, panel.key];
    const row = scroll?.querySelector<HTMLElement>(".row.open");
    if (!row || !scroll) return;
    const below = row.nextElementSibling ?? row;
    const [box, top, end] = [scroll.getBoundingClientRect(), row.getBoundingClientRect().top, below.getBoundingClientRect().bottom];
    if (top < box.top) scroll.scrollTop -= box.top - top + 8;
    else if (end > box.bottom) scroll.scrollTop += Math.min(end - box.bottom + 8, top - box.top);
  });
</script>

{#snippet place(r: Omit<Row, "node"> & { node: Node | null }, stop?: number)}
  {@const n = opened(r)}
  <StarRow row={r} {stop} detail={n && detailOf(atlas, n, panel.key, here)} facts={n ? facts(n).filter((f) => !(stop && f.layer === "trip")) : []} offer={n && offer(n)} {lit} plan={n && planOf(n)} {onpick} {onplan} />
{/snippet}

<aside class="pane" data-panel aria-label={panel.title}>
  {#if panel.crumbs.length}
    <nav class="trail" aria-label="Up from here">
      <span class="crumbs">
        {#each panel.crumbs as c (c.name)}
          <button type="button" class="crumb" onclick={() => ongo(c.to)}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 18-6-6 6-6" /></svg>{c.name}</button>
        {/each}
      </span>
      {#if next}
        <span class="hop">
          <button type="button" title={next[0].name} aria-label={next[0].name} onclick={() => onhop(next[0])}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m18 15-6-6-6 6" /></svg></button>
          <button type="button" title={next[1].name} aria-label={next[1].name} onclick={() => onhop(next[1])}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg></button>
        </span>
      {/if}
    </nav>
  {/if}
  <header>
    <h2>{panel.title}</h2>
    <p>{panel.sub}</p>
  </header>
  {#if panel.figures.length}
    <div class="figs">
      {#each panel.figures as f (f.label)}<div><b>{f.value}</b><span>{f.label}</span></div>{/each}
    </div>
  {/if}
  {#if panel.kinds.length}
    <div class="kinds" role="group" aria-label="Show one kind">
      {#each panel.kinds as k (k.kind)}
        <button type="button" class:on={kind === k.kind} class:off={kind && kind !== k.kind} aria-pressed={kind === k.kind} title={OUTPOST[k.kind].many} aria-label={OUTPOST[k.kind].many} onclick={() => onkind(k.kind)}>
          <Glyph id={k.kind} hue={kind && kind !== k.kind ? "--text-faint" : "--text"} />{k.n}
        </button>
      {/each}
    </div>
  {/if}
  <div class="scroll" bind:this={scroll} onscroll={() => (last = scroll?.scrollTop ?? 0)}>
    {#if panel.found.length}
      <section>
        <h3>On the map</h3>
        {#each panel.found as f (f.id)}
          {@const open = finds.has(f.id) && f.rows.length > 0}
          <button type="button" class="find" aria-expanded={open} disabled={!f.rows.length} onclick={() => flip(f.id)}>
            <span class="tag"><LayerTag layer={f.layer} icon paths={f.icon ? [f.icon] : undefined} /></span><span class="what">{f.name}</span>
            <span class="value">{f.rows.length || "None here"}</span>
            <svg class:open viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
          </button>
          {#if open}
            {@const all = unfolded.has(`${panel.key}|find ${f.id}`)}
            <div class="in">
              {#each all ? f.rows : f.rows.slice(0, FEW) as r (r.node.id)}<StarRow row={r} onpick={seek} />{/each}
              {#if !all && f.rows.length > FEW}<button type="button" class="all" onclick={() => unfold(`find ${f.id}`)}>Show all {f.rows.length}</button>{/if}
            </div>
          {/if}
        {/each}
      </section>
    {/if}
    {#if about.length}
      <section>
        <h3>Here</h3>
        {#each about as f (f.layer)}
          <div class="fact" style="--hue: var({LAYER[f.layer].hue})"><i></i><span class="what">{f.name}<small>{f.small}</small></span><span class="value">{f.value}</span></div>
        {/each}
      </section>
    {/if}
    {#if panel.key === TRIP}
      <section>
        {#each stops as s, i (i)}
          {@render place({ node: s.node, has: [], name: s.name, small: s.what, value: s.gm === null ? (s.node && s.node === here ? "You are here" : "") : s.gm < 0.0005 ? "" : `${s.gm < 10 ? s.gm.toFixed(1) : Math.round(s.gm)} Gm` }, i + 1)}
        {/each}
      </section>
    {/if}
    {#each panel.sections as s (s.id)}
      {@const rows = shownOf(s.id, s.rows, s.few)}
      <section>
        <h3>{s.title}<span>{s.note}</span></h3>
        {#each rows as r (r.node.id)}{@render place(r)}{/each}
        {#if rows.length < s.rows.length}
          <button type="button" class="all" onclick={() => unfold(s.id)}>Show all {s.rows.length}</button>
        {/if}
      </section>
    {/each}
    {#if panel.sites.length}
      {@const all = unfolded.has("floors") || panel.sites.length <= FEW + 1}
      <section>
        <h3>Floor maps</h3>
        {#each all ? panel.sites : panel.sites.slice(0, FEW) as s (s.id)}
          <button type="button" class="site" onclick={() => onplan(s)}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER.floors.icon} /></svg>
            <span class="what">{s.name}<small>{s.part ?? s.near}</small></span>
          </button>
        {/each}
        {#if !all}<button type="button" class="all" onclick={() => (unfolded = new Set([...unfolded, "floors"]))}>Show all {panel.sites.length}</button>{/if}
      </section>
    {/if}
  </div>
  {#if panel.surface || panel.key === TRIP}
    <footer>
      {#if panel.surface}<button type="button" class="btn" onclick={onsurface}>See the surface</button>{/if}
      {#if panel.key === TRIP}<a class="btn" href="/plans">Open in Plans</a>{/if}
    </footer>
  {/if}
</aside>

<style>
  .pane {
    position: absolute;
    top: 12px;
    right: 12px;
    bottom: 12px;
    z-index: 8;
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
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  .crumbs,
  .hop {
    display: flex;
    min-width: 0;
  }
  .crumb,
  .hop button {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 8px 0 4px;
    border-radius: var(--radius-chip);
    font-size: 0.84rem;
    white-space: nowrap;
    color: var(--text-dim);
    cursor: pointer;
  }
  .hop button {
    justify-content: center;
    width: 28px;
    padding: 0;
  }
  .crumb:hover,
  .hop button:hover {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
  }
  svg {
    flex: none;
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  header {
    padding: 14px 16px 12px;
    border-bottom: 1px solid var(--border);
  }
  header:has(+ .figs) {
    border-bottom: 0;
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
    white-space: nowrap;
    color: var(--text-strong);
  }
  .figs span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }

  /* What is on the ground, one button per kind: it filters list and globe. */
  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }
  .kinds button {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 9px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font: 400 0.75rem var(--font-mono);
    color: var(--text);
    cursor: pointer;
  }
  .kinds button:hover {
    border-color: color-mix(in srgb, var(--text) 25%, var(--border));
  }
  .kinds .on {
    border-color: var(--accent-border);
    background: var(--accent-fill);
    color: var(--text-strong);
  }
  .kinds .off {
    color: var(--text-dim);
  }

  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-anchor: none;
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
  .find,
  .site,
  .all {
    all: unset;
    box-sizing: border-box;
    display: flex;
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
  .all {
    padding-left: 34px;
    color: var(--text-dim);
  }
  .site svg {
    width: 16px;
    height: 16px;
    color: color-mix(in srgb, var(--hue-sky) 70%, var(--text));
  }
  .find:not(:disabled):hover,
  .site:hover,
  .all:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .crumb:focus-visible,
  .hop button:focus-visible,
  .kinds button:focus-visible,
  .find:focus-visible,
  .site:focus-visible,
  .all:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .find .what {
    flex: 1;
  }
  .find:disabled {
    cursor: default;
    color: var(--text-dim);
  }
  .tag {
    display: flex;
    justify-content: center;
    width: 16px;
  }
  .find svg {
    color: var(--text-dim);
    transition: transform 0.12s;
  }
  .find svg.open {
    transform: rotate(90deg);
  }
  .find:disabled svg {
    visibility: hidden;
  }
  .in {
    padding-left: 26px;
  }
  .in .all {
    padding-left: 34px;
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
  .fact {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    padding: 5px 8px;
    font-size: 0.84rem;
  }
  .fact i {
    width: 8px;
    height: 8px;
    margin: 0 4px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--hue) 75%, var(--bg-sunk));
  }
  .value {
    color: var(--text-dim);
  }
  footer {
    display: flex;
    gap: 8px;
    padding: 12px 16px;
    border-top: 1px solid var(--border);
  }
  footer .btn {
    flex: 1;
    justify-content: center;
    text-align: center;
    text-decoration: none;
  }
</style>
