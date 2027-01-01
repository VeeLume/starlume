<script lang="ts">
  // Above the missions of a link from Crafting or Plans: those that can give
  // one blueprint, or those that count toward opening another mission. What it
  // takes at best, and how far you are.
  import { Hammer, LockOpen } from "lucide-svelte";
  import type { MissionEntryView } from "$lib/bindings";
  import ListHead from "$lib/components/browse/ListHead.svelte";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { addBlueprintPlan, plansStore } from "$lib/state/plans.svelte";
  import { sessionStore } from "$lib/state/session.svelte";
  import { standingStore } from "$lib/state/standing.svelte";
  import { blueprintChance, countsPoints, gateProgress, minutesOf, missionTitle, oddsText, plainText, poolDraw, runsAll, runsOf, span } from "./model";

  type Gate = MissionEntryView["chain_gates"][number];
  let {
    missions,
    blueprint = null,
    unlock = null,
  }: {
    /** The entries in scope. */
    missions: MissionEntryView[];
    blueprint?: { guid: string; name: string } | null;
    unlock?: { target: MissionEntryView; gate: Gate } | null;
  } = $props();

  const best = (ns: (number | null)[]) => {
    const real = ns.filter((n): n is number => n != null);
    return real.length ? Math.min(...real) : null;
  };
  const known = $derived(blueprintsStore.fetchedAt != null);
  /** What you own counts once it was read: a run gives one you lack. */
  const owns = $derived((g: string) => known && blueprintsStore.owns(g));
  const progress = $derived(unlock ? gateProgress(unlock.gate, standingStore.completed, standingStore.tags) : null);
  /** Each mission's runs, and the time those take. */
  const ways = $derived(
    missions.map((m) => {
      const way = unlock?.gate.missions.find((c) => c.contracts.some((x) => m.contracts.includes(x)));
      const runs = blueprint ? runsAll(poolDraw(m, blueprint.guid, owns)) : way && progress ? runsOf(progress.left, way) : null;
      const time = minutesOf(m, sessionStore.runMinutes);
      return { runs, min: runs != null && time ? runs * time.min : null };
    }),
  );
  const runs = $derived(best(ways.map((w) => w.runs)));
  const quickest = $derived(best(ways.map((w) => w.min)));
  const pool = $derived(
    blueprint ? (missions[0]?.blueprint_rewards.find((p) => p.blueprints.some((b) => b.blueprint_record_guid === blueprint.guid)) ?? null) : null,
  );
  const fmt = (n: number) => n.toLocaleString("en-US");
  const figures = $derived.by(() => {
    const first = [];
    if (blueprint) first.push({ value: oddsText(missions.reduce((p, m) => Math.max(p, blueprintChance(m, blueprint.guid, owns)), 0)), label: "at best" });
    else if (unlock && progress) {
      const what = countsPoints(unlock.gate) ? "points" : "runs";
      const need = fmt(unlock.gate.need);
      first.push(standingStore.known ? { value: `${fmt(Math.min(progress.have, unlock.gate.need))} of ${need}`, label: `${what} done` } : { value: need, label: `${what} needed` });
    }
    return [
      ...first,
      ...(runs == null ? [] : [{ value: fmt(runs), label: `${runs === 1 ? "run" : "runs"} ${blueprint ? "to have it" : "at the fewest"}` }]),
      ...(quickest == null ? [] : [{ value: span(quickest), label: "at the quickest" }]),
    ];
  });
</script>

{#snippet actions()}
  {#if blueprint}
    <PlanPair
      plan={plansStore.blueprintOf(blueprint.guid)}
      add={(parked) => addBlueprintPlan(blueprint.guid, parked)}
      what="the {blueprint.name} blueprint"
      blocked={known && blueprintsStore.owns(blueprint.guid) ? "You own this blueprint" : ""}
    />
  {/if}
{/snippet}

<ListHead
  icon={blueprint ? Hammer : LockOpen}
  hue="var(--primary)"
  title={blueprint ? blueprint.name : unlock ? `Opens ${plainText(missionTitle(unlock.target))}` : ""}
  {figures}
  {actions}
/>
{#if pool && pool.blueprints.length > 1}
  <p>
    One of {pool.blueprints.length}:
    {#each pool.blueprints as b, i (b.blueprint_record_guid)}<span class:want={b.blueprint_record_guid === blueprint?.guid}>{b.name ?? "?"}</span
      >{i < pool.blueprints.length - 1 ? ", " : ""}{/each}
  </p>
{/if}

<style>
  p {
    margin: 10px 10px 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .want {
    font-weight: 500;
    color: var(--text-strong);
  }
</style>
