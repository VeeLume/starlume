<script lang="ts">
  // The rock on the calculator, flat on the page: its name and where it is
  // from, the scanner's four figures (as the scanner reads them with the beam
  // on, or the bare rock's), what is in it, and how far to sit from it.
  import type { MiningCatalogView, MiningReportView } from "$lib/bindings";
  import { miningStore, parseNumber, readingAccepted } from "$lib/state/mining.svelte";
  import Composition from "./Composition.svelte";
  import Distance from "./Distance.svelte";
  import Facts from "./Facts.svelte";
  import { int, namesOf, ownLasers, rockName } from "./format";
  import { TIPS } from "./words";

  let { catalog, report, beam }: { catalog: MiningCatalogView; report: MiningReportView | null; beam: "on" | "off" } = $props();

  const names = $derived(namesOf(catalog));
  const rock = miningStore.rock;
  const rows = $derived(
    rock.rows.flatMap((r) => {
      const percent = parseNumber(r.percent);
      if (!r.element || percent === null || percent <= 0) return [];
      const q = parseNumber(r.quality);
      return [{ name: names.get(r.element) ?? "Unknown", percent, quality: q === null ? null : Math.round(q) }];
    }),
  );
  const mass = $derived(miningStore.massOverride ?? parseNumber(rock.mass, true));
  const source = $derived(miningStore.source);
  const fromGame = $derived(source?.pick === "Read from the game");
  const yours = $derived(report?.yours ?? null);
  const on = $derived(beam === "on" && yours !== null);
  const distance = $derived(ownLasers(miningStore.loadout).find((l) => l.distanceM !== null)?.distanceM ?? null);

  // The panel as it was read, for a reading that was taken over.
  const capture = $derived(miningStore.capture?.kind === "rock" ? miningStore.capture : null);
  const picture = $derived(fromGame && readingAccepted(capture) ? (capture?.preview ?? null) : null);
  let shown = $state(false);

  const facts = $derived([
    { label: "Mass", value: mass === null ? "–" : `${int(mass)} t`, tip: TIPS.mass },
    { label: "Volume", value: report ? `${report.rock.scu.toFixed(1)} SCU` : "–", tip: TIPS.volume },
    {
      label: "Resistance",
      value: !report ? "–" : on && yours ? `${yours.scannerResistancePct.toFixed(0)}%` : `${(report.rock.gadgetResistance * 100).toFixed(0)}%`,
      tip: TIPS.resistance,
    },
    {
      label: "Instability",
      value: !report ? "–" : on && yours ? yours.scannerInstability.toFixed(1) : report.rock.gadgetInstability.toFixed(1),
      tip: TIPS.instability,
    },
  ]);
</script>

<section class="rock" aria-label="The rock">
  <header>
    <h2>{rockName(rows, source?.rockType)}</h2>
    {#if rows.length || mass !== null}
      <p>
        {#if source}<span>{fromGame ? `Read at ${source.place}` : source.place}</span>{#if !fromGame}<span>{source.pick}</span>{/if}{:else}<span>Typed in</span>{/if}
        {#if picture}<button type="button" class="link" onclick={() => (shown = !shown)}>{shown ? "Hide the panel" : "Show the panel"}</button>{/if}
      </p>
    {/if}
  </header>
  {#if picture && shown}<img src={picture} alt="The scan panel as it was read" />{/if}
  {#if rows.length || mass !== null}
    <Facts {facts} cols={2} />
    <h3>What is in it</h3>
    <Composition {rows} />
    <Distance {yours} {distance} />
  {:else}
    <p class="none">Scan a rock in mining mode and press Read scan. You can also type one in, or roll one in the Rock finder.</p>
  {/if}
</section>

<style>
  .rock {
    min-width: 0;
    font-size: 0.875rem;
  }
  header {
    padding: 4px 0 12px;
  }
  h2,
  h3 {
    margin: 0;
  }
  h3 {
    padding: 18px 0 4px;
  }
  header p {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    margin: 2px 0 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  img {
    display: block;
    width: 100%;
    margin-bottom: 12px;
    border-radius: var(--radius);
  }
  .none {
    margin: 0;
    color: var(--text-dim);
  }
  .link {
    all: unset;
    color: var(--primary-text);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .link:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
