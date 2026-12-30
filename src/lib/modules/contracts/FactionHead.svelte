<script lang="ts">
  // Above a faction's missions: where you are with it, the way to its next
  // rank, and its ladder. A press on a rank shows what starts there, and Plan
  // and Bookmark are then for that rank.
  import type { Snippet } from "svelte";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { addRankPlan, plansStore } from "$lib/state/plans.svelte";
  import { namesRanks, type FactionEntry } from "./model";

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
  /** How full a rank's bar is: yours by how far you are toward the next. */
  function fill(i: number): number {
    if (!ladder || faction.score == null || i > faction.you) return 0;
    const [lo, hi] = [ladder.reps[i], ladder.reps[i + 1]];
    if (i < faction.you || hi == null || hi <= lo) return 100;
    if (faction.score <= lo) return 0;
    return Math.max(6, Math.min(100, ((faction.score - lo) / (hi - lo)) * 100));
  }
</script>

<div class="line">
  {#if title}{@render title()}{:else}<h2>{faction.name}</h2>{/if}
  {#if faction.score != null}<span class="fact"><b>{fmt(faction.score)}</b>rep</span>{/if}
  <span class="grow"></span>
  {#if ladder && ranked && goal >= 0 && faction.score != null}
    <span class="fact"><b>{fmt(Math.max(0, ladder.reps[goal] - faction.score))}</b>rep to {ladder.ranks[goal]}</span>
  {/if}
  {#if ranked}
    <PlanPair
      plan={plan ? plansStore.rankOf(plan.geid, plan.scope, plan.standing) : undefined}
      add={(parked) => (plan ? addRankPlan(plan, parked) : Promise.resolve(false))}
      what={plan?.rank ?? ""}
      blocked={plan ? "" : faction.score == null ? "Read your ranks to plan one" : "You hold the top rank"}
    />
  {/if}
</div>
{#if ladder && ranked && ladder.ranks.length <= 9}
  <div class="ladder" role="group" aria-label="Ranks">
    {#each ladder.ranks as name, i (i)}
      <button
        type="button"
        class:me={i === faction.you}
        class:on={i === rank}
        aria-pressed={i === rank}
        data-tip="{name}, from {fmt(ladder.reps[i])} rep"
        onclick={() => onrank(i === rank ? -1 : i)}
      >
        <i><u style:width="{fill(i)}%"></u></i>
        <span>{name}</span>
        <small>{fmt(faction.perRank[i])} <em>{faction.perRank[i] === 1 ? "mission" : "missions"}</em></small>
      </button>
    {/each}
  </div>
{/if}

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 12px;
    min-height: 32px;
  }
  h2 {
    margin: 0;
  }
  .grow {
    flex: 1;
  }
  .fact {
    font-size: 0.75rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .fact b {
    margin-right: 5px;
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .ladder {
    container-type: inline-size;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    margin: 4px -4px -6px;
  }
  button {
    all: unset;
    display: block;
    min-width: 0;
    padding: 6px 4px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  i {
    display: block;
    height: 8px;
    margin-bottom: 6px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--muted);
  }
  u {
    display: block;
    height: 100%;
    background: var(--success);
  }
  button:hover {
    background: var(--secondary);
  }
  .on,
  .on:hover {
    background: var(--accent);
  }
  .on i {
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }
  .on > span {
    color: var(--text-strong);
  }
  button > span,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.75rem;
    line-height: 1.3;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--text-faint);
  }
  em {
    font-style: normal;
  }
  @container (max-width: 520px) {
    em {
      display: none;
    }
  }
  button:hover > span {
    color: var(--text);
  }
  .me > span {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
</style>
