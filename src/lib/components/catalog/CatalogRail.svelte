<script lang="ts" module>
  export type Tab = "kinds" | "shop" | "loot";
</script>

<script lang="ts">
  // The left column of Items: its kinds, or the shops and the loot it comes
  // from. A kind and a place narrow the list together, so each counts what the
  // other one leaves.
  import { LayoutList } from "lucide-svelte";
  import type { CatalogSource } from "$lib/bindings";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import { KIND_GROUPS, placeGroups, placeName, placeText, type Place } from "$lib/catalog/browse";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";
  import SourceRail from "./SourceRail.svelte";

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
</script>

<SourceRail label="Kinds and places" tabs={TABS} bind:tab>
  {#if tab === "kinds"}
    <RailEntry icon={LayoutList} hue="var(--muted-foreground)" name="All items" n={kinds.get("") ?? 0} on={!kind} onclick={() => onkind("")} />
    {#each KIND_GROUPS as g (g.name)}
      <p class="label">{g.name}</p>
      {#each g.kinds as k (k)}
        <RailEntry {...lookOf(k)} name={k} n={kinds.get(k) ?? 0} on={kind === k} onclick={() => onkind(k)} />
      {/each}
    {/each}
  {:else}
    {@const from = tab}
    {@const look = SOURCE_LOOK[from]}
    {@const every = source === from && !place}
    <RailEntry {...look} name={from === "shop" ? "Every shop" : "All loot"} n={all[from]} on={every} onclick={() => onplace(every ? "" : from, null)} />
    {#each systems as s (s.system)}
      <p class="label">{s.system || "Elsewhere"}</p>
      {#each s.places as { place: p, n } (p.key)}
        {@const on = p.key === place?.key}
        <button type="button" class:on aria-pressed={on} style:--hue={look.hue} onclick={() => onplace(on ? "" : from, on ? null : p)}>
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
</SourceRail>

<style>
  button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    width: 100%;
    height: 44px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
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
