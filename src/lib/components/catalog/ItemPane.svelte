<script lang="ts">
  // One item opened: its facts, then every way to get it, each source with
  // its three best and the rest on demand. Crafting says whether you own the
  // blueprint and leads to the Crafting page, which has the materials
  // (Valerie, 2026-12-22).
  import type { CatalogDetailView, CatalogSource } from "$lib/bindings";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { inLoadouts } from "$lib/catalog/ships";
  import { SOURCES, SOURCE_NAME, fmtChance, fmtChances, fmtCraft, fmtN, plural, spotNames, type Shelved } from "$lib/catalog/model";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { craftingStore } from "$lib/state/crafting.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import ItemPlan from "./ItemPlan.svelte";
  import PaneHead from "./PaneHead.svelte";
  import PaneSection, { type Line } from "./PaneSection.svelte";

  let { shelved, detail }: { shelved: Shelved; detail: CatalogDetailView | undefined } = $props();

  const look = $derived(lookOf(shelved.shelf.name));
  const crafting = $derived(settingsStore.current?.enabled_modules.includes("crafting") ?? false);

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
        return { source, caption: c.seconds ? fmtCraft(c.seconds) : "", lines: [{ main: ownedText(c.blueprint), under: missions, go: href ? { label: "Recipe", href } : undefined }] };
      }
      case "reward":
        return d.rewards.length ? { source, caption: "", lines: d.rewards.map((title) => ({ main: title })) } : null;
      case "loot":
        return d.loot.length
          ? {
              source,
              caption: "Chance per container",
              lines: d.loot.map((l) => ({
                main: l.name,
                under: l.places > 1 ? `${plural(l.places, "place")} ${l.onBody ? "on" : "in"} ${l.at}` : l.at === l.name ? "" : l.at,
                value: fmtChances(l.low, l.high),
                valueUnder: plural(l.containers, "container"),
                inside: l.spots.map((s) => ({
                  main: s.at,
                  under: spotNames(s.names, s.unmarked),
                  value: fmtChance(s.chance),
                  valueUnder: plural(s.containers, "container"),
                })),
              })),
            }
          : null;
      case "ship":
        return d.ships.length
          ? {
              source,
              caption: plural(d.ships.length, "ship"),
              lines: d.ships.map((s) => ({
                main: s.name,
                under: inLoadouts(s.carrying, s.loadouts),
                href: `/catalog/ships?sel=${encodeURIComponent(s.name)}`,
                value: fmtN(s.missions),
                unit: s.missions === 1 ? "mission" : "missions",
              })),
            }
          : null;
    }
  }
  const sections = $derived(detail ? SOURCES.map((s) => section(s, detail)).filter((s) => s !== null) : []);
</script>

<article>
  <PaneHead {look} title={shelved.item.name} sub={shelved.shelf.one}>
    <ItemPlan item={shelved.item} />
  </PaneHead>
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
    {#key shelved.key}
      {#each sections as s (s.source)}
        <PaneSection title={SOURCE_NAME[s.source]} look={SOURCE_LOOK[s.source]} caption={s.caption} lines={s.lines} best />
      {:else}
        <p class="none">No known source</p>
      {/each}
    {/key}
  {/if}
</article>

<style>
  article {
    /* The pane's own padding is the kit's. */
    display: flex;
    flex-direction: column;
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
  .none {
    margin: 0;
    padding: 12px 0;
    font-size: 0.84rem;
    color: var(--text-dim);
  }
</style>
