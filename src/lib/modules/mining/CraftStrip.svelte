<script lang="ts">
  // A head's laser tried as crafted at a quality (one for every material): the
  // solver gives it the recipe's power, and Plans takes it from here. Nothing
  // for a laser no blueprint makes.
  import { NumberInput, Segmented } from "@veelume/ui";
  import type { LaserInputView, MiningCatalogView } from "$lib/bindings";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { addCraftPlan, loadPlans, plansStore } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { laserShort } from "./format";

  let {
    catalog,
    head,
    onchange,
  }: { catalog: MiningCatalogView; head: LaserInputView | null; onchange: (quality: number | null) => void } = $props();

  const BEST = 1000;

  const laser = $derived(catalog.lasers.find((l) => l.id === head?.laser) ?? null);
  const crafted = $derived(head?.quality ?? null);
  /** The quality "Crafted" sets: the last one tried, the best to start. */
  let tried = $state(BEST);
  $effect(() => {
    if (crafted !== null) tried = crafted;
  });
  function setQuality(v: number) {
    tried = Math.min(Math.max(Math.round(v), 0), BEST);
    onchange(tried);
  }
  const plansOn = $derived(settingsStore.current?.enabled_modules.includes("plans") ?? false);
  $effect(() => {
    if (plansOn && plansStore.plans === null) void loadPlans();
  });
  const planOf = $derived(laser?.blueprint ? plansStore.craftOf(laser.blueprint) : undefined);
  const plan = (parked: boolean) =>
    laser?.blueprint ? addCraftPlan(laser.blueprint, 1, crafted ?? tried, parked) : Promise.resolve(false);
</script>

{#if laser?.blueprint}
  <!-- The same controls in both states, so nothing moves as it toggles. -->
  <div class="craft">
    <span class="name">{laserShort(laser.name)}</span>
    <Segmented
      options={[
        { value: "sold", label: "As sold" },
        { value: "crafted", label: "Crafted" },
      ]}
      value={crafted === null ? "sold" : "crafted"}
      onchange={(v) => onchange(v === "sold" ? null : tried)}
    />
    <label class:dim={crafted === null} data-tip="The quality every material reaches; 500 is stock"
      >Quality
      <NumberInput
        class="w-20"
        label="Quality"
        value={crafted ?? tried}
        disabled={crafted === null}
        onchange={(v) => v !== null && setQuality(v)}
      /></label
    >
    <span class="grow"></span>
    <PlanPair plan={planOf} add={plan} what={crafted !== null ? `it, crafted at Q${crafted}` : ""} blocked={crafted !== null ? "" : "Mark it crafted to plan it"} />
  </div>
{/if}

<style>
  .craft {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 0 8px;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--accent-fill-faint);
    font-size: var(--text-small);
  }
  .name {
    color: var(--text-dim);
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-dim);
  }
  label.dim {
    opacity: 0.5;
  }
  .grow {
    flex: 1;
  }
</style>
