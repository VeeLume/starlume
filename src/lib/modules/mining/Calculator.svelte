<script lang="ts">
  // The calculator: the rock on the left, how to crack it in the middle, your
  // ship on the right as the place to change it. A laser or a module opens the
  // part picker under the plan's figures, so they follow each pick. The solve
  // (mod-mining) runs when the rock, the tried mass or the loadout changes;
  // the layout owns that trigger.
  import { Placeholder } from "@veelume/ui";
  import type { LoadoutView, MiningCatalogView } from "$lib/bindings";
  import BarLead from "$lib/components/BarLead.svelte";
  import { miningStore, onCalculator, setOwnLasers } from "$lib/state/mining.svelte";
  import PartPicker from "./PartPicker.svelte";
  import Plan from "./Plan.svelte";
  import ReadingNote from "./ReadingNote.svelte";
  import RockBar from "./RockBar.svelte";
  import RockDialog from "./RockDialog.svelte";
  import RockPanel from "./RockPanel.svelte";
  import ShipPane from "./ShipPane.svelte";
  import { ownLasers } from "./format";

  let { catalog, channel, loadout }: { catalog: MiningCatalogView; channel: string; loadout: LoadoutView } = $props();

  let editRock = $state(false);
  let beam = $state<"on" | "off">("on");
  /** The open part picker (`L<head>`, `S<head>:<slot>`); page-local. */
  let open = $state("");

  const report = $derived(miningStore.report);
  const own = $derived(ownLasers(loadout));
</script>

<BarLead><RockBar {catalog} {beam} onbeam={(b) => (beam = b)} onedit={() => (editRock = true)} /></BarLead>

{#snippet picker()}
  <PartPicker
    {catalog}
    {channel}
    target={open}
    lasers={own}
    build={onCalculator}
    onpick={(next) => {
      open = "";
      void setOwnLasers(next);
    }}
    oncraft={(next) => void setOwnLasers(next)}
    onclose={() => (open = "")}
  />
{/snippet}

<ReadingNote onedit={() => (editRock = true)} />
<div class="calc">
  <div class="rock"><RockPanel {catalog} {report} {beam} /></div>
  <div class="mid">
    {#if miningStore.solveError}
      <p class="error">{miningStore.solveError}</p>
      {#if open}{@render picker()}{/if}
    {:else if report?.yours}
      <Plan {catalog} {report} yours={report.yours} {loadout} picker={open ? picker : undefined} />
    {:else if open}
      {@render picker()}
    {:else if !miningStore.solving}
      <Placeholder>{own.length ? "The plan shows here once there is a rock." : "Pick a laser to see how the rock cracks."}</Placeholder>
    {/if}
  </div>
  <div class="ship"><ShipPane {catalog} {channel} {loadout} {report} {open} onopen={(k) => (open = open === k ? "" : k)} /></div>
</div>

<RockDialog open={editRock} onclose={() => (editRock = false)} {catalog} />

<style>
  /* Wide: three columns, each scrolling for itself and ending at the window's
     edge. Narrower: the rock and the ship under each other beside the plan. */
  .calc {
    flex: 1;
    display: grid;
    grid-template: minmax(0, 1fr) / clamp(340px, 27%, 440px) minmax(0, 1fr) clamp(320px, 22%, 360px);
    gap: 0 32px;
    min-height: 0;
    margin-bottom: calc(-1 * var(--content-pad));
  }
  .calc > div {
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .rock {
    border-radius: 12px 12px 0 0;
  }
  /* The scroll bar stands in the gap, so the columns keep their edges. */
  .calc .mid {
    padding-right: 16px;
    margin-right: -16px;
  }
  .calc .ship {
    padding: 4px 14px 16px 0;
    margin-right: -14px;
  }
  .error {
    margin: 0;
  }
  @media (max-width: 1500px) {
    .calc {
      flex: none;
      grid-template: auto 1fr / 340px minmax(0, 1fr);
      gap: 20px 28px;
      margin-bottom: 0;
    }
    .calc > div,
    .calc .mid,
    .calc .ship {
      overflow: visible;
      padding: 0;
      margin: 0;
    }
    .rock {
      grid-area: 1 / 1;
      border-radius: 12px;
    }
    .ship {
      grid-area: 2 / 1;
    }
    .mid {
      grid-area: 1 / 2 / span 2;
    }
  }
  @media (max-width: 900px) {
    .calc {
      grid-template: none / minmax(0, 1fr);
    }
    .calc > div {
      grid-area: auto;
    }
  }
</style>
