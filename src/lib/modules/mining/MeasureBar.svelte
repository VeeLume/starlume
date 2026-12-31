<script lang="ts">
  // What Loadouts and Crew measure on, picked in the bar: every rock that
  // spawns, one ore's, or the calculator's, and in which system.
  import { Select, type SelectOption } from "@veelume/ui";
  import type { MiningCatalogView } from "$lib/bindings";
  import { miningStore, miningUi } from "$lib/state/mining.svelte";
  import { toneOf } from "./comfort";
  import { namesOf } from "./format";
  import { rockLabel, spawningOres } from "./ores";

  let {
    catalog,
    cracks,
    onchange = undefined,
  }: {
    catalog: MiningCatalogView;
    /** The percent of an ore's rocks what is on show cracks ("" every rock),
     *  so the menu says where it is worth a look; null: not measured. */
    cracks: (ore: string) => number | null;
    onchange?: () => void;
  } = $props();

  const TONES = { good: "success", warn: "warning", bad: "destructive" } as const;
  const onRock = $derived(miningUi.measure === "rock");
  const figure = (ore: string) => {
    const v = onRock ? null : cracks(ore);
    return v === null ? {} : { meter: v / 100, detail: `${v}%`, tone: TONES[toneOf(v)] };
  };
  const rock = $derived(rockLabel(miningStore.report?.rock.mass ?? null, miningStore.source?.rockType ?? null));
  const options = $derived<SelectOption[]>([
    { value: "all", label: "Every rock", ...figure("") },
    { value: "rock", label: "The calculator's rock", ...(rock ? { detail: rock } : {}) },
    ...spawningOres(miningStore.areas?.areas ?? [], namesOf(catalog)).map((o) => ({ value: o.id, label: o.name, group: "One ore", ...figure(o.id) })),
  ]);
  const systems = $derived([{ value: "all", label: "All systems" }, ...(miningStore.places ?? []).map((s) => ({ value: s.name, label: s.name }))]);

  function pick(v: string) {
    onchange?.();
    miningUi.measure = v === "rock" ? "rock" : "all";
    miningUi.measureOre = v === "rock" || v === "all" ? "" : v;
  }
</script>

<Select label="Measured on" {options} value={onRock ? "rock" : miningUi.measureOre || "all"} onchange={pick} />
{#if !onRock}
  <Select label="System" options={systems} value={miningUi.measureSys} onchange={(v) => (miningUi.measureSys = v)} />
{/if}
