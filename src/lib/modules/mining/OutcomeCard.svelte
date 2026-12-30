<script lang="ts">
  // The outcome for your ship: our player model's simulated tries as one
  // bar, then cracks, overcharges, time, the ore the cracks kept and the
  // heaviest rock of this kind the ship breaks. "Crack" is the share that
  // lost no piece (the client drops pieces, and their ore, the fuller the
  // danger pool is at the crack), not the game's label.
  import { Figure, Figures } from "@veelume/ui";
  import type { MiningReportView } from "$lib/bindings";
  import { int, secs } from "./format";
  import OutcomeBar from "./OutcomeBar.svelte";

  let { report }: { report: MiningReportView } = $props();

  const e = $derived(report.yours?.eval ?? null);
  const d = $derived(e?.difficulty ?? null);
</script>

<section class="card outcome">
  {#if e}
    <p class="card-title">{d ? `${d.runs} simulated tries` : "Can't break"}</p>
    <OutcomeBar {d} />
    <Figures>
      {#if d}
        <Figure label="Crack" value={String(Math.round(d.controlled * 100))} class="text-success" />
        <Figure label="Overcharge" value={String(Math.round(d.overcharged * 100))} class="text-destructive" />
        <Figure label="Time" value={secs(d.medianTimeS)} />
        {#if e.oreKept !== null}
          <div data-tip="The share of the rock's ore the cracks kept on average: an overcharge drops pieces and their ore"><Figure label="Ore kept" value="{Math.round(e.oreKept * 100)}%" class={e.oreKept < 0.95 ? "text-destructive" : ""} /></div>
        {/if}
      {:else}
        <Figure label="Power short" value={int(e.need - e.power)} class="text-destructive" />
      {/if}
      <Figure label="Max mass" value="{int(e.margin * report.rock.mass)} t" />
    </Figures>
  {:else}
    <p class="card-title">No laser</p>
  {/if}
</section>

<style>
  .outcome {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--bg-raised);
  }
  .card-title {
    margin: 0;
  }
</style>
