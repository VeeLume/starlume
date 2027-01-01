<script lang="ts">
  // The part picker, laid over the page: every part that fits the port with its
  // two ratings, the figures it is chosen by, what it does to the ship and where
  // to get it. Left what tells the options apart; right the picked one next to
  // the part in the slot (./PartPane), where it is fitted. A double click or
  // Enter in the search fits too; Escape closes. A fitted part a blueprint makes
  // can be tried as crafted at a minimum quality per stat its recipe moves
  // (./CraftBar): the page and this list then read it crafted, and Plans takes
  // it from here.
  import { ArrowDownWideNarrow, ArrowUpNarrowWide, Coins, Hammer, LayoutList, PackageCheck, Store, X } from "lucide-svelte";
  import { Button, SearchField, Select } from "@veelume/ui";
  import type { CandidateView, CraftMarkView, Plan, StatView, TourView } from "$lib/bindings";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import CraftBar from "./CraftBar.svelte";
  import PartPane from "./PartPane.svelte";
  import type { RatePart } from "./model/partRating";
  import { ratingHeads } from "./model/partRating";
  import { asked, bare, facetsOf, figuresOf, firstOrder, held, inList, ordersOf, shipFigures, sorted, sourceOf, under, whatIs } from "./model/offer";

  let {
    title,
    slots,
    hue,
    icon,
    list,
    error,
    count,
    rate,
    hurts = null,
    blueprints = null,
    coolantAsked = null,
    tour = null,
    sortBy = "",
    craft = null,
    channel = null,
    plans = null,
    oncraft = () => {},
    oncompare = () => {},
    onplan = async () => false,
    onpick,
    onclose,
  }: {
    title: string;
    /** What the port takes: "4 slots of size 3". */
    slots: string;
    hue: string;
    icon: unknown;
    list: CandidateView[] | null;
    error: string;
    /** How many ports the pick goes to. */
    count: number;
    rate: RatePart;
    /** How many ships a gun's shot can damage, of how many. */
    hurts?: { of: number; by: (stats: StatView[]) => number } | null;
    /** The blueprints you have, by what they make (`Type Name`). */
    blueprints?: ReadonlySet<string> | null;
    /** The coolant the ship asks for now, /s. */
    coolantAsked?: number | null;
    /** The ship's moon tour (which planet, how many hops). */
    tour?: TourView | null;
    /** What the list is sorted by at first, when not by what the type is
     *  chosen by. */
    sortBy?: string;
    /** The fitted part, when a blueprint makes it: its blueprint and its
     *  crafted mark (`quality` null while it is as sold; `slots` a quality
     *  per recipe slot, empty when all are at `quality`). */
    craft?: { blueprint: string; quality: number | null; slots: number[] } | null;
    /** The game data's channel, for the recipe. */
    channel?: string | null;
    /** Plans, when the module is on: the plan the part has already. */
    plans?: { plan: Plan | undefined } | null;
    /** Mark the fitted part crafted at a quality per slot; null: as sold. */
    oncraft?: (slots: number[] | null) => void;
    /** Compare the other options crafted: per crafting property, the
     *  qualities of the fitted part's slots moving it; null: as sold. */
    oncompare?: (byStat: Record<string, number[]> | null) => void;
    /** Plan it crafted at these minimums: a plan, or `parked` a bookmark. */
    onplan?: (slots: number[], parked: boolean) => Promise<boolean>;
    /** Fit `item` (null: leave the port empty), crafted at the mark its row was
     *  compared at; `one`: only in the first of the ports. */
    onpick: (item: string | null, craft: CraftMarkView | null, one: boolean) => void;
    onclose: () => void;
  } = $props();

  const all = $derived(list ?? []);
  const kind = $derived(all[0]?.itemType ?? "");
  const figures = $derived(figuresOf(all));
  const columns = $derived(inList(kind, figures));
  const ships = $derived(shipFigures(kind, { tour, coolantAsked }).filter((f) => all.some((c) => f.get(c) !== null)));
  /** The ship's figure the list shows the change of: never the signatures. */
  const impact = $derived(ships.find((f) => f.key !== "em" && f.key !== "ir") ?? null);
  const heads = $derived(ratingHeads(kind));
  const fitted = $derived(all.find((c) => c.fitted) ?? null);

  // ── Narrowing ─────────────────────────────────────────────────────────────
  const canCraft = (c: CandidateView) => !!blueprints?.has(`${c.itemType} ${c.name}`);
  const FROM = [
    { id: "held", name: "You hold", icon: PackageCheck, has: (c: CandidateView) => held(c) > 0 },
    { id: "shops", name: "In shops", icon: Store, has: (c: CandidateView) => c.shops.length > 0 },
    { id: "craft", name: "You can craft", icon: Hammer, has: canCraft },
    { id: "players", name: "Players sell", icon: Coins, has: (c: CandidateView) => asked(c) !== null },
  ];
  let q = $state("");
  let from = $state("");
  let picked = $state<Record<string, string>>({});
  const facets = $derived(facetsOf(all));
  /** Left after every narrowing but the one named. */
  const left = (except = "") => {
    const words = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
    return all.filter(
      (c) =>
        words.every((w) => `${c.name} ${c.recordName}`.toLowerCase().includes(w)) &&
        (except === "from" || !from || FROM.find((f) => f.id === from)!.has(c)) &&
        facets.every((f) => f.id === except || !picked[f.id] || f.of(c) === picked[f.id]),
    );
  };

  // ── Order ─────────────────────────────────────────────────────────────────
  const orders = $derived(ordersOf(all, figures, ships));
  // svelte-ignore state_referenced_locally
  let sort = $state(sortBy);
  let down = $state(true);
  const order = $derived(orders.find((o) => o.key === sort) ?? firstOrder(kind, orders));
  const rows = $derived(sorted(left(), order, down));

  // ── The picked one ────────────────────────────────────────────────────────
  let chosen = $state<string | null>(null);
  const shown = $derived(rows.find((c) => c.item === chosen) ?? rows[0] ?? null);
  let beside = $state(true);
  let box = $state<HTMLElement>();

  function fit(c: CandidateView | null) {
    if (c && !c.fitted) onpick(c.item, c.craft, false);
  }
  function onkeydown(e: KeyboardEvent) {
    const at = e.target as HTMLElement | null;
    if (at?.closest("[role=listbox], [role=menu], [role=dialog] [role=dialog]")) return;
    if (e.key === "Escape") {
      if (e.defaultPrevented || (!beside && chosen)) return;
      onclose();
    } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && !at?.closest("input[type=range], [role=combobox], [role=radiogroup]")) {
      const i = rows.findIndex((c) => c.item === shown?.item);
      const next = rows[i + (e.key === "ArrowDown" ? 1 : -1)];
      if (!next) return;
      e.preventDefault();
      chosen = next.item;
      box?.querySelector(`[data-item="${CSS.escape(next.item)}"]`)?.scrollIntoView({ block: "nearest" });
    }
  }
  /** The change of the ship's figure with this part in. */
  function change(c: CandidateView): { text: string; under: string; tone: string } {
    if (c.fitted) return { text: "Fitted", under: "now", tone: "" };
    const now = impact?.get(c) ?? null;
    const was = impact && fitted ? impact.get(fitted) : null;
    if (!impact || now === null) return { text: "–", under: impact?.unit ?? "", tone: "" };
    if (was === null) return { text: impact.fmt(now), under: impact.unit, tone: "" };
    const text = impact.by(Math.abs(now - was));
    if (text === impact.by(0)) return { text: "±0", under: impact.unit, tone: "" };
    return { text: `${now > was ? "+" : "-"}${text}`, under: impact.unit, tone: now > was === impact.better > 0 ? "good" : "bad" };
  }
  const first = (node: HTMLElement) => node.querySelector("input")?.focus();
</script>

<svelte:window {onkeydown} />

{#snippet railOf(close: () => void)}
  <nav class="rail" aria-label="Narrow the parts">
    <RailEntry icon={LayoutList} {hue} name="All" n={left("from").length} on={!from} onclick={() => ((from = ""), close())} />
    {#each FROM as f (f.id)}
      <RailEntry icon={f.icon} {hue} name={f.name} n={left("from").filter(f.has).length} on={from === f.id} onclick={() => ((from = from === f.id ? "" : f.id), close())} />
    {/each}
    {#each facets as f (f.id)}
      <h3>{f.label}</h3>
      {#each f.values as v (v)}
        <RailEntry {icon} {hue} name={v} n={left(f.id).filter((c) => f.of(c) === v).length} on={picked[f.id] === v} onclick={() => ((picked[f.id] = picked[f.id] === v ? "" : v), close())} />
      {/each}
    {/each}
  </nav>
{/snippet}

{#snippet head(menu: import("svelte").Snippet | undefined)}
  {@const Icon = icon as import("svelte").Component<{ size?: number; strokeWidth?: number }>}
  <div class="top">
    <span class="tile"><Icon size={23} strokeWidth={1.7} /></span>
    <div class="name"><h2>{title}</h2><p>{slots}</p></div>
    {#if menu}{@render menu()}{/if}
    <div class="find" {@attach first}>
      <SearchField placeholder="Find a part" value={q} onsearch={(t) => (q = t)} onkeydown={(e) => e.key === "Enter" && fit(shown)} />
    </div>
    <Select label="Sort by" options={orders.map((o) => ({ value: o.key, label: o.label }))} value={order?.key ?? ""} onchange={(k) => ((sort = k), (down = true))} />
    <Button variant="secondary" title={down ? "Best first" : "Worst first"} onclick={() => (down = !down)}
      >{#if down}<ArrowDownWideNarrow size={16} />{:else}<ArrowUpNarrowWide size={16} />{/if}</Button
    >
  </div>
{/snippet}

{#snippet body()}
  <div class="rows" class:unrated={!heads.length} style:--figs={columns.length} bind:this={box}>
    {#if error}
      <p class="none">{error}</p>
    {:else if !list}
      <p class="none">Reading what fits…</p>
    {:else}
      {#if heads.length}<div class="row heads"><span class="r1">{heads[0]}</span><span class="r2">{heads[1]}</span></div>{/if}
      {#each rows as c (c.item)}
        {@const d = change(c)}
        {@const s = sourceOf(c)}
        <button type="button" class="row" class:on={beside && c === shown} data-item={c.item} aria-pressed={c === shown} onclick={() => (chosen = c.item)} ondblclick={() => fit(c)}>
          <span class="sz">S{c.size}</span>
          <span class="what"><b data-tip={c.name}>{c.name}</b><small>{#each whatIs(c) as w (w)}<span>{w}</span>{/each}{#if c.craft}<span class="made">crafted Q{c.craft.quality}</span>{/if}</small></span>
          {#if heads.length}
            {#each rate(c.itemType, c.size, c.stats) as r (r.key)}<span class="rt" style:--on="{r.strength * 100}%" data-tip={r.tip}>{r.points ?? "–"}</span>{/each}
          {/if}
          {#each columns as f (f.key)}
            {@const sold = c.stats.find((x) => x.key === f.key)?.stock ?? null}
            <span class="fig"><b class:made={sold !== null} data-tip={sold !== null ? `As sold: ${bare(f, sold)}` : undefined}>{bare(f, f.get(c.stats))}</b><small>{under(f)}</small></span>
          {/each}
          {#if impact}<span class="fig by"><b class={d.tone}>{d.text}</b><small>{d.under}</small></span>{/if}
          <span class="fig src" data-tip="{s.value} {s.from}"><b class:good={s.have} class:dim={s.none}>{s.value}</b><small>{s.from}</small></span>
        </button>
      {/each}
      {#if !rows.length}<p class="none">Nothing matches.</p>{/if}
    {/if}
  </div>
{/snippet}

{#snippet pane()}
  {#if shown}
    <PartPane
      c={shown}
      {fitted}
      {figures}
      {ships}
      ports={count}
      {rate}
      {hurts}
      craftable={canCraft(shown)}
      {hue}
      {icon}
      back={beside ? undefined : { label: "All parts", press: () => (chosen = null) }}
      {onpick}
    />
  {:else}<div></div>{/if}
{/snippet}

<div class="sheet" role="dialog" aria-label="Pick a part for {title}" style:--hue={hue}>
  <BrowseColumns bind:beside rail={railOf} railLabel="Narrow the parts" heading="Narrow" listLabel="Parts that fit" {head} list={body} {pane} picked={chosen !== null} onback={() => (chosen = null)} />
  {#if craft}<CraftBar {craft} {channel} {count} {plans} {oncraft} {oncompare} {onplan} />{/if}
  <footer>
    <span>{all.length} parts fit</span>
    <Button variant="secondary" onclick={() => onpick(null, null, false)}>Leave empty</Button>
    <Button variant="secondary" onclick={onclose}><X size={15} />Close</Button>
  </footer>
</div>

<style>
  .sheet {
    --content-pad: 0px;
    --browse-rail-width: 200px;
    --browse-pane: clamp(340px, 32%, 560px);
    display: flex;
    flex-direction: column;
    height: 100%;
    box-sizing: border-box;
    padding: 14px 14px 10px;
    border-radius: 12px;
    background: var(--popover);
    box-shadow: var(--shadow-panel);
    animation: in 140ms var(--easing);
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  .rail {
    height: 100%;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  h3 {
    margin: 16px 0 4px;
    padding-left: 10px;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-dim);
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    padding-bottom: 10px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 11px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .name {
    flex: 1;
    min-width: 9rem;
    margin-left: 4px;
  }
  h2 {
    margin: 0;
    font: 700 1.625rem / 1.12 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
  }
  .top p {
    margin: 3px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .find {
    width: 13rem;
  }
  .rows {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    font-variant-numeric: tabular-nums;
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 44px 44px repeat(var(--figs), 4.25rem) 5.5rem 7.5rem;
    column-gap: 8px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.3;
    cursor: pointer;
  }
  .unrated .row {
    grid-template-columns: 30px minmax(0, 1fr) repeat(var(--figs), 5rem) 7.5rem;
  }
  button.row:hover {
    background: var(--secondary);
  }
  button.row.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  button.row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .heads {
    position: sticky;
    top: 0;
    z-index: 1;
    height: 22px;
    background: var(--popover);
    font-size: 0.75rem;
    color: var(--text-dim);
    cursor: default;
  }
  .r1,
  .r2 {
    grid-row: 1;
    grid-column: 3;
    text-align: center;
    white-space: nowrap;
  }
  .r2 {
    grid-column: 4;
  }
  .sz {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    font-size: 0.75rem;
    font-weight: 700;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .what,
  .fig {
    min-width: 0;
  }
  .what > *,
  .fig > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row b {
    font-weight: var(--weight-semibold);
  }
  .row small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .what small span + span {
    margin-left: 12px;
  }
  .fig {
    text-align: right;
  }
  .rt {
    display: grid;
    place-items: center;
    height: 28px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
    font-weight: 700;
    color: var(--foreground);
  }
  .made,
  .row small .made {
    color: color-mix(in srgb, var(--hue-quality) 70%, var(--text-strong));
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .dim {
    color: var(--text-dim);
  }
  .none {
    margin: 18px 10px;
    font-size: 0.875rem;
    color: var(--text-dim);
  }
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 10px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  footer span {
    flex: 1;
    padding-left: 10px;
  }
  /* The figures go before the names do; the picked one shows them all. */
  @container rows (max-width: 760px) {
    .fig:not(.by, .src) {
      display: none;
    }
    .row {
      grid-template-columns: 30px minmax(0, 1fr) 40px 40px 5.5rem 7rem;
    }
    .unrated .row {
      grid-template-columns: 30px minmax(0, 1fr) 7rem;
    }
  }
</style>
