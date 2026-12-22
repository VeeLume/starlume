<script lang="ts">
  // One item opened: its facts, then every way to get it, each source with
  // its three best and the rest on demand. Crafting says whether you own the
  // blueprint and leads to the Crafting page, which has the materials
  // (Valerie, 2026-12-22).
  import { ArrowUpRight } from "lucide-svelte";
  import type { CatalogDetailView, CatalogSource } from "$lib/bindings";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { SOURCES, SOURCE_NAME, fmtChance, fmtCraft, fmtN, plural, type Shelved } from "$lib/catalog/model";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { craftingStore } from "$lib/state/crafting.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import ItemPlan from "./ItemPlan.svelte";

  let { shelved, detail }: { shelved: Shelved; detail: CatalogDetailView | undefined } = $props();

  const FIRST = 3;
  const look = $derived(lookOf(shelved.shelf.name));
  const Icon = $derived(look.icon);
  const crafting = $derived(settingsStore.current?.enabled_modules.includes("crafting") ?? false);

  /** Sources shown in full, of the item in view. */
  let full = $state<string[]>([]);
  $effect(() => {
    void shelved.key;
    full = [];
  });

  interface Line {
    main: string;
    under?: string;
    value?: string;
    unit?: string;
    href?: string;
  }
  interface Section {
    source: CatalogSource;
    caption: string;
    lines: Line[];
  }

  /** Owned is certain; not owned only once the game has been read. */
  const ownedText = (blueprint: string) =>
    craftingStore.owns(blueprint) ? "Blueprint owned" : blueprintsStore.fetchedAt ? "Blueprint not owned" : "Blueprint";

  function section(source: CatalogSource, d: CatalogDetailView): Section | null {
    switch (source) {
      case "shop":
        return d.shops.length
          ? {
              source,
              caption: plural(d.shops.length, "shop"),
              lines: d.shops.map((s) => ({ main: s.terminal, under: s.place, value: fmtN(s.price), unit: "aUEC" })),
            }
          : null;
      case "market":
        return d.market
          ? { source, caption: "", lines: [{ main: "Average asking price", under: plural(d.market.listings, "listing"), value: fmtN(d.market.price), unit: "aUEC" }] }
          : null;
      case "craft": {
        const c = d.craft;
        if (!c) return null;
        const missions = c.missions ? (c.missions === 1 ? "1 mission gives it" : `${fmtN(c.missions)} missions give it`) : "";
        const href = crafting ? `/crafting?sel=${encodeURIComponent(c.family)}` : undefined;
        return { source, caption: c.seconds ? fmtCraft(c.seconds) : "", lines: [{ main: ownedText(c.blueprint), under: missions, href }] };
      }
      case "reward":
        return d.rewards.length ? { source, caption: "", lines: d.rewards.map((title) => ({ main: title })) } : null;
      case "loot":
        return d.loot.length
          ? {
              source,
              caption: "Chance per container",
              lines: d.loot.map((l) => ({ main: l.place, under: plural(l.containers, "container"), value: fmtChance(l.chance) })),
            }
          : null;
    }
  }
  const sections = $derived(detail ? SOURCES.map((s) => section(s, detail)).filter((s) => s !== null) : []);
</script>

<article class="item" style="--hue: {look.hue}">
  <header>
    <span class="tile"><Icon size={16} /></span>
    <div>
      <h2>{shelved.item.name}</h2>
      <p>{shelved.shelf.one}</p>
    </div>
    <ItemPlan item={shelved.item} />
  </header>
  {#if detail}
    {#if detail.facts.length}
      <dl>
        {#each detail.facts as f (f.label)}
          <div>
            <dt>{f.label}</dt>
            <dd title={f.value}>{f.value}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    {#each sections as s (s.source)}
      {@const from = SOURCE_LOOK[s.source]}
      {@const SourceIcon = from.icon}
      {@const all = full.includes(s.source)}
      <section>
        <h3 style="--hue: {from.hue}"><SourceIcon size={15} />{SOURCE_NAME[s.source]}<span class="caption">{s.caption}</span></h3>
        {#each all ? s.lines : s.lines.slice(0, FIRST) as l, i (i)}
          <div class="line" class:first={i === 0}>
            <span class="main"><span title={l.main}>{l.main}</span>{#if l.under}<small>{l.under}</small>{/if}</span>
            {#if l.href}
              <a class="go" href={l.href}>Recipe<ArrowUpRight size={14} /></a>
            {:else if l.value}
              <span class="value">{l.value}{#if l.unit}<small>{l.unit}</small>{/if}</span>
            {/if}
          </div>
        {/each}
        {#if s.lines.length > FIRST}
          <button type="button" class="more" onclick={() => (full = all ? full.filter((x) => x !== s.source) : [...full, s.source])}>
            {all ? "Show fewer" : `Show all ${fmtN(s.lines.length)}`}
          </button>
        {/if}
      </section>
    {:else}
      <section class="none">No known source</section>
    {/each}
  {/if}
</article>

<style>
  .item {
    /* The pane's own padding is the kit's. */
    display: flex;
    flex-direction: column;
  }
  header {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.2rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  header p {
    margin: 2px 0 0;
    font-size: 0.78rem;
    color: var(--text-dim);
  }
  .tile {
    display: grid;
    place-items: center;
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    border: 1px solid color-mix(in srgb, var(--hue) 26%, var(--border));
    border-radius: var(--radius);
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
    background: color-mix(in srgb, var(--hue) 12%, var(--bg-raised));
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 24px;
    margin: 0;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }
  dl div {
    display: flex;
    flex-direction: column-reverse;
    gap: 1px;
    min-width: 0;
  }
  dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.92rem;
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  dt {
    font-size: 0.72rem;
    color: var(--text-dim);
  }
  section {
    padding: 12px 0 10px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
  }
  section:last-child {
    border-bottom: 0;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 0 6px;
    font-family: var(--font-body);
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-strong);
  }
  h3 :global(svg) {
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
  }
  .caption {
    margin-left: auto;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    padding: 4px 0;
    font-size: 0.84rem;
  }
  .line + .line {
    border-top: 1px solid color-mix(in srgb, var(--border) 45%, transparent);
  }
  .main {
    min-width: 0;
    color: var(--text);
  }
  .main > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .value {
    white-space: nowrap;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .value small {
    margin-left: 5px;
  }
  .first .value {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .value small {
    font-weight: 400;
  }
  .go {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 500;
    color: var(--accent);
    text-decoration: none;
  }
  .go:hover,
  .more:hover {
    text-decoration: underline;
  }
  .more {
    all: unset;
    padding: 6px 0 2px;
    font-size: 0.78rem;
    color: var(--accent);
    cursor: pointer;
  }
  .go:focus-visible,
  .more:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .none {
    font-size: 0.84rem;
    color: var(--text-dim);
  }
</style>
