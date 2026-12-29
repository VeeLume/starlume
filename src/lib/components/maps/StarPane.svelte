<script lang="ts">
  // The panel over the star map: where one is, with the way up and the next
  // planet always in the same spot, what the map's layers show around here,
  // and what there is to go to.
  import { untrack } from "svelte";
  import type { OutpostKind, Service } from "$lib/bindings";
  import { gm, shortName, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { OUTPOST } from "$lib/maps/star/glyphs";
  import { LAYER, type Stop } from "$lib/maps/star/layers";
  import { TRIP, beside, type At } from "$lib/maps/star/nav";
  import { FEW, detailOf, roleOf, type Fact, type Panel, type Row } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import { hueOf, offText, under, type Errand, type Off } from "$lib/maps/star/yours";
  import Glyph from "./Glyph.svelte";
  import LayerTag from "./LayerTag.svelte";
  import MapPane from "./MapPane.svelte";
  import StarRow from "./StarRow.svelte";

  let {
    atlas,
    panel,
    yours,
    away,
    refuel,
    stops,
    sel,
    here,
    now,
    kind,
    facts,
    offer,
    lit,
    onpick,
    onfind,
    ongo,
    onhop,
    onkind,
    oninto,
    onfly,
    onsurface,
  }: {
    atlas: Atlas;
    panel: Panel;
    /** What is there for you around here, in order. */
    yours: Errand[];
    away: (n: Node) => Off;
    /** Where the ship can refuel; `low`: it should think of it. */
    refuel: { low: boolean; known: boolean; at: { node: Node; off: number; pads: string }[] } | null;
    /** The trip's, where the panel shows it. */
    stops: Stop[];
    sel: string;
    here: Node | null;
    /** Unix ms. */
    now: number;
    kind: OutpostKind | "";
    facts: (n: Node) => Fact[];
    offer: (n: Node) => Offer;
    /** The services the map shows. */
    lit: Service[];
    /** A row of this list. */
    onpick: (n: Node) => void;
    /** A place that is in none of its lists. */
    onfind: (n: Node) => void;
    ongo: (to: At) => void;
    /** The planet or moon before or after. */
    onhop: (n: Node) => void;
    onkind: (k: OutpostKind) => void;
    /** Go inside a place: its outside, or its floor plan. */
    oninto: (n: Node) => void;
    onfly: (n: Node) => void;
    onsurface: () => void;
  } = $props();

  const next = $derived(panel.body && beside(atlas.systems.get(panel.body.system)!, panel.body));
  const about = $derived(panel.body ? facts(panel.body).filter((f) => !yours.length || !(["contract", "plan", "items"] as string[]).includes(f.layer)) : []);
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
  <StarRow row={r} {stop} detail={n && detailOf(atlas, n, panel.key, here, now)} facts={n ? facts(n).filter((f) => !(stop && f.layer === "trip")) : []} offer={n && offer(n)} {lit} {onpick} {oninto} {onfly} />
{/snippet}

{#snippet hop()}
  {#if next}
    <span class="hop">
      <button type="button" title={next[0].name} aria-label={next[0].name} onclick={() => onhop(next[0])}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m18 15-6-6-6 6" /></svg></button>
      <button type="button" title={next[1].name} aria-label={next[1].name} onclick={() => onhop(next[1])}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 9 6 6 6-6" /></svg></button>
    </span>
  {/if}
{/snippet}
{#snippet fuel()}
  {#if refuel}
    {@const all = unfolded.has(`${panel.key}|refuel`)}
    <section>
      <h3>Refuel<span>{refuel.known ? `${refuel.at.length} in range` : ""}</span></h3>
      {#each all ? refuel.at : refuel.at.slice(0, FEW) as p (p.node.id)}
        <button type="button" class="errand" style="--hue: var({LAYER.refuel.hue})" onclick={() => seek(p.node)}>
          <i></i><span class="what">{shortName(p.node)}<small>{roleOf(atlas, p.node)}</small></span><span class="value">{p.node === here ? "Here" : gm(p.off)}<small>{p.pads ? `Pads ${p.pads}` : ""}</small></span>
        </button>
      {/each}
      {#if !all && refuel.at.length > FEW}<button type="button" class="all" onclick={() => unfold("refuel")}>Show all {refuel.at.length}</button>{/if}
    </section>
  {/if}
{/snippet}
{#snippet kinds()}
  {#if panel.kinds.length}
    <div class="kinds" role="group" aria-label="Show one kind">
      {#each panel.kinds as k (k.kind)}
        <button type="button" class:on={kind === k.kind} class:off={kind && kind !== k.kind} aria-pressed={kind === k.kind} title={OUTPOST[k.kind].many} aria-label={OUTPOST[k.kind].many} onclick={() => onkind(k.kind)}>
          <Glyph id={k.kind} hue={kind && kind !== k.kind ? "--text-faint" : "--text"} />{k.n}
        </button>
      {/each}
    </div>
  {/if}
{/snippet}
{#snippet foot()}
  {#if panel.surface || panel.key === TRIP}
    <footer>
      {#if panel.surface}<button type="button" class="btn" onclick={onsurface}>See the surface</button>{/if}
      {#if panel.key === TRIP}<a class="btn" href="/plans">Open in Plans</a>{/if}
    </footer>
  {/if}
{/snippet}

<MapPane
  title={panel.title}
  sub={panel.sub}
  crumbs={panel.crumbs.map((c) => ({ name: c.name, go: () => ongo(c.to) }))}
  figures={panel.figures}
  bind:scroll
  onscroll={() => (last = scroll?.scrollTop ?? 0)}
  beside={hop}
  top={kinds}
  {foot}
>
  {#if refuel?.low}{@render fuel()}{/if}
  {#if yours.length}
    {@const all = unfolded.has(`${panel.key}|you`)}
    <section>
      <h3>For you</h3>
      {#each all ? yours : yours.slice(0, FEW) as e (e.id)}
        <button type="button" class="errand" style="--hue: var({hueOf(e)})" onclick={() => seek(e.node)}>
          <i></i><span class="what">{e.name}<small>{under(e)}</small></span><span class="value">{e.value}<small>{offText(away(e.node))}</small></span>
        </button>
      {/each}
      {#if !all && yours.length > FEW}<button type="button" class="all" onclick={() => unfold("you")}>Show all {yours.length}</button>{/if}
    </section>
  {/if}
  {#if !refuel?.low}{@render fuel()}{/if}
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
      {#each about as f, i (i)}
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
</MapPane>

<style>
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
  .hop {
    display: flex;
  }
  .hop button {
    justify-content: center;
    width: 28px;
    padding: 0;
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

  .find,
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
  .find:not(:disabled):hover,
  .all:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .kinds button:focus-visible,
  .find:focus-visible,
  .all:focus-visible {
    outline: 2px solid var(--primary);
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
  .errand {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .errand:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .errand:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .errand .what {
    color: var(--text-strong);
  }
  .errand .value {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .errand,
  .fact {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    padding: 5px 8px;
    font-size: 0.84rem;
  }
  .errand i,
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
