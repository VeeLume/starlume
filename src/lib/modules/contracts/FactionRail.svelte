<script lang="ts">
  // The factions: how many missions each has for you now, and where you are on
  // its ladder. Those whose rank was not read stand apart: no reading is not a
  // low rank. Its foot says how old the reading is, and reads again. Beside
  // the list in a wide window, in the head's menu in a narrow one.
  import { Button } from "@veelume/ui";
  import { refreshStanding, standingStore } from "$lib/state/standing.svelte";
  import { ago } from "$lib/modules/plans/model";
  import { namesRanks, type FactionEntry, type MissionRow } from "./model";

  let {
    rows,
    factions,
    picked,
    onpick,
  }: {
    rows: MissionRow[];
    factions: FactionEntry[];
    /** A faction's name, "none", "events" or "" for all. */
    picked: string;
    onpick: (faction: string) => void;
  } = $props();

  const known = $derived(standingStore.known);
  const fmt = (n: number) => n.toLocaleString("en-US");
  /** Those you can take; all of them while your ranks are not read. */
  const count = (test: (r: MissionRow) => boolean) => rows.filter((r) => (!known || r.standing === "open") && test(r)).length;
  const top = $derived([
    { id: "", name: "All factions", n: count((r) => !r.event) },
    { id: "none", name: "No faction", n: count((r) => !r.faction && !r.event) },
    { id: "events", name: "Events", n: count((r) => r.event) },
  ]);
  const mine = $derived(factions.filter((f) => f.you >= 0));
  const rest = $derived(factions.filter((f) => f.you < 0));
</script>

{#snippet entry(id: string, name: string, n: number, f?: FactionEntry)}
  {@const ladder = f && f.you >= 0 && f.ladder && namesRanks(f.ladder) ? f.ladder : null}
  <button type="button" class="fac" class:two={!!ladder} class:on={picked === id} aria-pressed={picked === id} onclick={() => onpick(id)}>
    <span class="line"><span class="name">{name}</span><span class="n" class:zero={!n}>{fmt(n)}</span></span>
    {#if ladder && f}
      <span class="line">
        <small>{ladder.ranks[f.you]}</small>
        {#if ladder.ranks.length <= 9}
          <span class="steps" aria-hidden="true">{#each ladder.ranks as _, i (i)}<i class:at={i <= f.you}></i>{/each}</span>
        {/if}
      </span>
    {/if}
  </button>
{/snippet}

<nav class="rail" aria-label="Factions">
  <div class="scroll">
    {#each top as t (t.id)}{@render entry(t.id, t.name, t.n)}{/each}
    {#if mine.length}
      <p class="label"><span>Your factions</span><span>You can take</span></p>
      {#each mine as f (f.name)}{@render entry(f.name, f.name, f.open, f)}{/each}
    {/if}
    {#if rest.length}
      <p class="label"><span>{known ? "Rank not read yet" : "Factions"}</span>{#if !known}<span>Missions</span>{/if}</p>
      {#each rest as f (f.name)}{@render entry(f.name, f.name, known ? f.open : f.missions, f)}{/each}
    {/if}
  </div>
  <div class="foot">
    <span>{standingStore.fetchedAt != null ? `Ranks read ${ago(standingStore.fetchedAt, Date.now())}` : "Your ranks are not read"}</span>
    <Button variant={known ? "secondary" : "primary"} onclick={() => void refreshStanding()} disabled={standingStore.refreshing}>
      {standingStore.refreshing ? "Reading…" : known ? "Read again" : "Read them"}
    </Button>
  </div>
  {#if standingStore.error}<p class="error">{standingStore.error}</p>{/if}
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .fac {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 1px;
    width: 100%;
    min-height: 34px;
    padding: 5px 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .fac.two {
    min-height: 46px;
  }
  .fac:hover {
    background: var(--secondary);
  }
  .fac.on {
    background: var(--accent);
  }
  .fac:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .name,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font-weight: 500;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .n.zero {
    color: var(--text-faint);
  }
  .steps {
    display: flex;
    flex: none;
    gap: 2px;
  }
  .steps i {
    width: 7px;
    height: 4px;
    border-radius: 1px;
    background: var(--muted);
  }
  .steps i.at {
    background: var(--success);
  }
  .label {
    display: flex;
    justify-content: space-between;
    margin: 0;
    padding: 14px 10px 4px;
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 0 10px 10px;
    border-top: 1px solid var(--border);
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .error {
    margin: 0;
    padding: 0 0 10px 10px;
    font-size: 0.75rem;
  }
</style>
