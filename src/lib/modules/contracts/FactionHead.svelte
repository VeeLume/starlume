<script lang="ts">
  // Above a faction's missions: where you are with it, the way to its next
  // rank, and its ladder. A press on a rank shows what starts there, and Plan
  // and Bookmark are then for that rank.
  import type { Snippet } from "svelte";
  import ListHead from "$lib/components/browse/ListHead.svelte";
  import PartBar from "$lib/components/browse/PartBar.svelte";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { addRankPlan, plansStore } from "$lib/state/plans.svelte";
  import { lookOf } from "./look";
  import { namesRanks, rankFill, type FactionEntry } from "./model";

  let {
    faction,
    rank,
    title = undefined,
    onrank,
  }: {
    faction: FactionEntry;
    rank: number;
    /** In place of its name: the menu that picks the faction. */
    title?: Snippet;
    onrank: (rank: number) => void;
  } = $props();

  const fmt = (n: number) => n.toLocaleString("en-US");
  const ladder = $derived(faction.ladder);
  const ranked = $derived(!!ladder && namesRanks(ladder));
  const next = $derived(ladder && faction.you >= 0 && faction.you + 1 < ladder.ranks.length ? faction.you + 1 : -1);
  /** The rank picked if it is still ahead, else the next one. */
  const goal = $derived(rank > faction.you ? rank : next);
  const plan = $derived(
    ladder && faction.geid && faction.scope && goal >= 0
      ? { faction: faction.name, geid: faction.geid, scope: faction.scope, standing: ladder.ids[goal], rank: ladder.ranks[goal] }
      : null,
  );
  const look = $derived(lookOf(faction.work));
  const figures = $derived([
    ...(faction.score == null
      ? [{ value: fmt(faction.missions), label: faction.missions === 1 ? "mission" : "missions" }]
      : [
          { value: fmt(faction.open), label: "you can take" },
          { value: fmt(faction.missions), label: "in all" },
          { value: fmt(faction.score), label: "rep" },
        ]),
    ...(ladder && ranked && goal >= 0 && faction.score != null
      ? [{ value: fmt(Math.max(0, ladder.reps[goal] - faction.score)), label: `rep to ${ladder.ranks[goal]}` }]
      : []),
  ]);
</script>

{#snippet actions()}
  {#if ranked}
    <PlanPair
      plan={plan ? plansStore.rankOf(plan.geid, plan.scope, plan.standing) : undefined}
      add={(parked) => (plan ? addRankPlan(plan, parked) : Promise.resolve(false))}
      what={plan?.rank ?? ""}
      blocked={plan ? "" : faction.score == null ? "Read your ranks to plan one" : "You hold the top rank"}
    />
  {/if}
{/snippet}

<ListHead icon={look.icon} hue={look.hue} title={title ?? faction.name} {figures} {actions} />
{#if ladder && ranked && ladder.ranks.length <= 9}
  <div class="ranks">
    <PartBar
      label="Ranks"
      unit={["mission", "missions"]}
      hue={look.hue}
      parts={ladder.ranks.map((name, i) => ({ key: String(i), name, sub: faction.perRank[i], fill: rankFill(faction, i), me: i === faction.you, tip: `${name}, from ${fmt(ladder.reps[i])} rep` }))}
      picked={rank < 0 ? "" : String(rank)}
      onpick={(key) => onrank(key ? Number(key) : -1)}
    />
  </div>
{/if}

<style>
  .ranks {
    padding: 8px 10px 0;
  }
</style>
