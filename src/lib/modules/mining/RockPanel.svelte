<script lang="ts">
  // The rock on the calculator, on ground in the colour of its ore: its name
  // and where it is from, its mix as cubes and in words, and the scanner's four
  // figures (as the scanner reads them with the beam on, or the bare rock's).
  import type { MiningCatalogView, MiningReportView } from "$lib/bindings";
  import { miningStore, parseNumber, readingAccepted } from "$lib/state/mining.svelte";
  import Composition from "./Composition.svelte";
  import OreMix from "./OreMix.svelte";
  import { int, namesOf, rockName } from "./format";
  import { oreHue } from "$lib/ores";
  import { partsOf } from "./ores";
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
  const parts = $derived(partsOf(rows));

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

<section class="rock" aria-label="The rock" style:--ore={oreHue(parts[0]?.name ?? "")}>
  <h2>{rockName(rows, source?.rockType)}</h2>
  {#if rows.length || mass !== null}
    <p>
      {#if source}<span>{fromGame ? `Read at ${source.place}` : source.place}</span>{#if !fromGame}<span>{source.pick}</span>{/if}{:else}<span>Typed in</span>{/if}
      {#if picture}<button type="button" class="link" onclick={() => (shown = !shown)}>{shown ? "Hide the panel" : "Show the panel"}</button>{/if}
    </p>
    {#if picture && shown}<img src={picture} alt="The scan panel as it was read" />{/if}
    {#if parts.length}
      <OreMix {parts} />
      <Composition {parts} />
    {/if}
    <dl>
      {#each facts as f (f.label)}
        <div><dt><span data-tip={f.tip}>{f.label}</span></dt><dd>{f.value}</dd></div>
      {/each}
    </dl>
  {:else}
    <p>Scan a rock in mining mode and press Read scan. You can also type one in, or roll one in the Rock finder.</p>
  {/if}
</section>

<style>
  .rock {
    box-sizing: border-box;
    min-width: 0;
    min-height: 100%;
    padding: 20px 24px 24px;
    border-radius: inherit;
    background: color-mix(in oklab, var(--ore) 9%, var(--background));
    font-size: 0.875rem;
  }
  h2 {
    margin: 0;
    font: 700 2.375rem / 1.1 var(--font-display);
    color: color-mix(in oklab, var(--ore) 62%, var(--foreground));
    overflow-wrap: anywhere;
  }
  p {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    margin: 6px 0 14px;
    color: var(--text-dim);
  }
  img {
    display: block;
    width: 100%;
    margin-bottom: 12px;
    border-radius: var(--radius);
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 8px 16px;
    margin: 18px 0 0;
    padding-top: 16px;
    border-top: 1px solid color-mix(in oklab, var(--ore) 24%, transparent);
    font-variant-numeric: tabular-nums;
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  dt span {
    border-bottom: 1px dotted color-mix(in srgb, var(--text-dim) 55%, transparent);
    cursor: help;
  }
  dd {
    margin: 2px 0 0;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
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
