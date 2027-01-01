<script lang="ts" module>
  export type Tab = "kinds" | "shop" | "loot";
</script>

<script lang="ts">
  // The left column of Items: its kinds, or the shops and the loot it comes
  // from. A kind and a place narrow the list together, so each counts what the
  // other one leaves.
  import { LayoutList } from "lucide-svelte";
  import type { CatalogSource } from "$lib/bindings";
  import BrowseRail from "$lib/components/browse/BrowseRail.svelte";
  import Choice from "$lib/components/Choice.svelte";
  import { KIND_GROUPS, placeGroups, placeName, placeText, type Place } from "$lib/catalog/browse";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";
  import { itemCatalog } from "$lib/state/itemCatalog.svelte";
  import { ago } from "$lib/text";

  let {
    tab = $bindable(),
    kinds,
    places,
    counts,
    all,
    kind,
    source,
    place,
    onkind,
    onplace,
  }: {
    tab: Tab;
    /** How many items each kind has with the picked place, and "" all of them. */
    kinds: Map<string, number>;
    places: Place[];
    /** How many each place has of the picked kind, by its index. */
    counts: Map<number, number>;
    /** How many of the picked kind are sold, and found as loot, anywhere. */
    all: Record<"shop" | "loot", number>;
    /** A kind, "" for all. */
    kind: string;
    source: string;
    place: Place | null;
    onkind: (kind: string) => void;
    /** A place, null for all with that source; "" leaves both. */
    onplace: (source: CatalogSource | "", place: Place | null) => void;
  } = $props();

  const TABS: { value: Tab; label: string }[] = [
    { value: "kinds", label: "Kinds" },
    { value: "shop", label: "Shops" },
    { value: "loot", label: "Loot" },
  ];
  const systems = $derived(tab === "kinds" ? [] : placeGroups(places, tab, counts));

  const prices = $derived(itemCatalog.prices);
  const note = $derived(
    prices?.fetchedAt
      ? `Prices read ${ago(prices.fetchedAt, Date.now())}`
      : !prices
        ? ""
        : !prices.online
          ? "Prices are not read"
          : prices.error
            ? "Prices could not be read"
            : "Reading prices…",
  );
</script>

{#snippet top()}
  <div class="modes"><Choice label="Browse by" options={TABS} value={tab} onchange={(t) => (tab = t as Tab)} /></div>
{/snippet}

{#snippet entry(name: string, n: number, on: boolean, Icon: typeof LayoutList, hue: string, press: () => void)}
  <button type="button" class="kind" class:on class:nil={!n} aria-pressed={on} style:--hue={hue} onclick={press}>
    <span class="icon"><Icon size={16} /></span>
    <span class="name">{name}</span>
    <small>{fmtN(n)}</small>
  </button>
{/snippet}

<!-- The lists are read again by themselves once UEX has new ones. -->
<BrowseRail label="Kinds and places" {top} {note} read busy={false} onread={prices && !prices.online ? undefined : null}>
  {#if tab === "kinds"}
    {@render entry("All items", kinds.get("") ?? 0, !kind, LayoutList, "var(--muted-foreground)", () => onkind(""))}
    {#each KIND_GROUPS as g (g.name)}
      <p class="label">{g.name}</p>
      {#each g.kinds as k (k)}
        {@const look = lookOf(k)}
        {@render entry(k, kinds.get(k) ?? 0, kind === k, look.icon, look.hue, () => onkind(k))}
      {/each}
    {/each}
  {:else}
    {@const from = tab}
    {@const look = SOURCE_LOOK[from]}
    {@const every = source === from && !place}
    {@render entry(from === "shop" ? "Every shop" : "All loot", all[from], every, look.icon, look.hue, () => onplace(every ? "" : from, null))}
    {#each systems as s (s.system)}
      <p class="label">{s.system || "Elsewhere"}</p>
      {#each s.places as { place: p, n } (p.key)}
        {@const on = p.key === place?.key}
        <button type="button" class="place" class:on aria-pressed={on} style:--hue={look.hue} onclick={() => onplace(on ? "" : from, on ? null : p)}>
          <span class="cell">
            <span class="name">{placeName(p.name)}</span>
            <small>{#each placeText(p) as t (t)}<span>{t}</span>{/each}</small>
          </span>
          <small>{fmtN(n)}</small>
        </button>
      {/each}
    {:else}
      <p class="none">{from === "shop" ? "No shop sells it." : "No place has it as loot."}</p>
    {/each}
  {/if}
</BrowseRail>

<style>
  .modes {
    margin-bottom: 8px;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .kind {
    grid-template-columns: 16px minmax(0, 1fr) auto;
    height: 36px;
  }
  .place {
    grid-template-columns: minmax(0, 1fr) auto;
    height: 44px;
  }
  button:hover {
    background: var(--secondary);
  }
  button.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  button.on .name {
    font-weight: var(--weight-semibold);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .nil {
    opacity: 0.45;
  }
  .icon {
    display: grid;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .cell {
    min-width: 0;
  }
  .cell > small {
    display: block;
  }
  .cell > small span {
    margin-right: 10px;
  }
  .name {
    display: block;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .label {
    margin: 0;
    padding: 14px 10px 4px;
  }
  .none {
    margin: 0;
    padding: 12px 10px;
    color: var(--text-dim);
  }
</style>
