<script lang="ts" module>
  export type Tab = "ships" | "parts" | "factions";
</script>

<script lang="ts">
  // The left column of Mission ships: the kinds of ship, the parts no shop
  // sells, or whose missions bring them. One of each holds together, so each
  // counts the ships the other two leave.
  import { Rocket, ScrollText } from "lucide-svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import { lookOf, shipLook } from "$lib/catalog/look";
  import { SHIP_KINDS, type ShipPart } from "$lib/catalog/ships";
  import SourceRail from "./SourceRail.svelte";

  let {
    tab = $bindable(),
    kinds,
    parts,
    factions,
    priced,
    kind,
    carries,
    faction,
    onkind,
    oncarries,
    onfaction,
  }: {
    tab: Tab;
    /** How many ships each kind has, and "" all of them. */
    kinds: Map<string, number>;
    parts: { name: string; parts: { part: ShipPart; count: number }[] }[];
    factions: { key: string; name: string; count: number }[];
    /** Shop prices were read once: the parts are the ones no shop sells. */
    priced: boolean;
    kind: string;
    carries: string;
    faction: string;
    /** "" for all, as the two below. */
    onkind: (kind: string) => void;
    oncarries: (guid: string) => void;
    onfaction: (key: string) => void;
  } = $props();

  const TABS: { value: Tab; label: string }[] = [
    { value: "ships", label: "Ships" },
    { value: "parts", label: "Parts" },
    { value: "factions", label: "Factions" },
  ];
</script>

{#snippet columns(what: string)}<p class="columns"><span>{what}</span><span>Ships</span></p>{/snippet}

<SourceRail label="Ships, parts and factions" tabs={TABS} bind:tab>
  {#if tab === "ships"}
    <RailEntry icon={Rocket} hue="var(--muted-foreground)" name="All ships" n={kinds.get("") ?? 0} on={!kind} onclick={() => onkind("")} />
    <p class="label">Kinds</p>
    {#each SHIP_KINDS as k (k)}
      <RailEntry {...shipLook(k)} name={k} n={kinds.get(k) ?? 0} on={kind === k} onclick={() => onkind(k)} />
    {/each}
  {:else if tab === "parts"}
    {@render columns(priced ? "Not in shops" : "On them")}
    {#each parts as g (g.name)}
      <p class="label">{g.name}</p>
      {#each g.parts as { part: p, count } (p.guid)}
        {@const on = p.guid === carries}
        <RailEntry {...lookOf(g.name)} name={p.name} detail={p.stat ?? ""} n={count} {on} onclick={() => oncarries(on ? "" : p.guid)} />
      {/each}
    {:else}
      <p class="none">These ships have only parts from shops.</p>
    {/each}
  {:else}
    {@render columns("Their missions bring")}
    {#each factions as f (f.key)}
      {@const on = f.key === faction}
      <RailEntry icon={ScrollText} hue="var(--hue-sand)" name={f.name} n={f.count} {on} onclick={() => onfaction(on ? "" : f.key)} />
    {/each}
  {/if}
</SourceRail>

<style>
  .label {
    margin: 0;
    padding: 14px 10px 4px;
  }
  .columns {
    display: flex;
    justify-content: space-between;
    margin: 0;
    padding: 6px 10px 4px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .columns + .label {
    padding-top: 6px;
  }
  .none {
    margin: 0;
    padding: 12px 10px;
    color: var(--text-dim);
  }
</style>
