<script lang="ts">
  // How to crack the rock: the one instruction for the window in large, how
  // the simulated tries went, then the charge bar in steps beside what one
  // wave does and each laser's part, and under it the other masses this rock
  // could have. One vocabulary: the climb is "Up to x%", the window "Keep at
  // x%", then Drop to minimum, Cut the beam, It will overcharge. With several
  // lasers the words are the lead's; picking one under Each laser shows its
  // own. A plan that does not work says why, with what would do better.
  import type { Snippet } from "svelte";
  import { Button } from "@veelume/ui";
  import type { LoadoutView, MiningCatalogView, MiningReportView, YourSetupView } from "$lib/bindings";
  import Pill from "$lib/components/Pill.svelte";
  import { miningStore, miningUi, parseNumber, setDistance, setLead, setMassOverride } from "$lib/state/mining.svelte";
  import { alternatives, byOutcome, improves } from "./alternatives";
  import ChargeBar from "./ChargeBar.svelte";
  import Facts, { type Fact } from "./Facts.svelte";
  import MassBand from "./MassBand.svelte";
  import Team from "./Team.svelte";
  import Waves from "./Waves.svelte";
  import { crackTitle, difficulty, int, operatorNames, operatorPlace, pct, stepLabel, steps as stepsOf, TONE_PILL } from "./format";
  import { TIPS } from "./words";

  let {
    catalog,
    report,
    yours,
    loadout,
    picker = undefined,
  }: {
    catalog: MiningCatalogView;
    report: MiningReportView;
    yours: YourSetupView;
    loadout: LoadoutView;
    /** The open part picker: it stands in the plan's place, so the
     *  instruction and the figures follow each pick. */
    picker?: Snippet;
  } = $props();

  let viewHeight = $state(900);

  const guide = $derived(yours.guide);
  const e = $derived(yours.eval);
  const d = $derived(e.difficulty);
  const steps = $derived(stepsOf(guide));
  const win = $derived(guide.windowHigh - guide.windowLow);
  const word = $derived(difficulty(e, guide));

  // One entry per operator of the report. The loadout changes first and the
  // report follows a solve later, so the two can disagree on how many lasers
  // there are (a crew ship just taken off): never index past either.
  const ops = $derived(yours.operators);
  const laserNames = $derived(operatorNames(loadout.lasers));
  const names = $derived(ops.map((_, k) => laserNames[k] ?? "?"));
  const saved = $derived(miningStore.state?.saved ?? []);
  const places = $derived(
    ops.map((_, i) => {
      if (i >= loadout.lasers.length) return "";
      const at = operatorPlace(loadout.lasers, i, (id) => saved.find((s) => s.id === id)?.name);
      return at.toLowerCase() === names[i].toLowerCase() ? "" : at;
    }),
  );
  const me = $derived(miningUi.me >= 0 && miningUi.me < ops.length ? miningUi.me : -1);
  const shown = $derived(me >= 0 ? ops[me] : null);
  const support = $derived(shown && !shown.lead ? shown : null);

  /** A support goes up to their throttle in the climb, keeps at it through the
   *  window and the drop, and cuts with everyone. */
  const cuts = (s: (typeof steps)[number]) => s.tone === "warn2" || (guide.tooMuchPower && s.half === "high");
  const hold = $derived(pct(support?.hold ?? 1));
  const acts = $derived(
    support ? steps.map((s) => (s.tone === "climb" ? `Up to ${hold}` : cuts(s) || s.tone === "bad" ? s.act : `Keep at ${hold}`)) : null,
  );
  const cutStep = $derived(steps.find(cuts) ?? null);

  const title = $derived(support ? `Keep at ${hold}` : crackTitle(guide, steps));
  const tone = $derived(support ? "good" : guide.unholdable && word.tone === "good" ? "warn" : word.tone);
  const side = $derived(
    support
      ? `${names[me]} stays at this${cutStep ? ` and cuts the beam at step ${stepLabel(cutStep)}` : ""}`
      : win > 0
        ? `The green part is ${(win * 100).toFixed(1)}% of the bar`
        : "",
  );

  const heaviest = $derived(e.margin * report.rock.mass);
  const facts = $derived<Fact[]>([
    {
      label: "Clean cracks",
      value: d ? pct(d.controlled) : "None",
      tip: TIPS.clean,
      tone: !d || d.controlled < 0.5 ? "bad" : d.controlled < 0.8 ? "warn" : "good",
    },
    d
      ? { label: "Overcharge", value: pct(d.overcharged), tip: TIPS.overcharge, tone: d.overcharged > 0.1 ? "bad" : undefined }
      : { label: "Power missing", value: int(Math.max(0, e.need - e.power)), tone: "bad" },
    { label: "Time", value: d?.medianTimeS != null ? `${Math.round(d.medianTimeS)} s` : "–", tip: TIPS.time },
    { label: "Ore kept", value: e.oreKept === null ? "–" : pct(e.oreKept), tip: TIPS.kept, tone: e.oreKept !== null && e.oreKept < 0.95 ? "bad" : undefined },
    { label: "Heaviest", value: `${int(heaviest)} t`, tip: TIPS.heaviest, tone: e.margin < 1 ? "bad" : undefined },
  ]);

  // When the plan does not work: why, and what does better. Backing off first
  // (a slower climb), then gadgets, modules and crew, best first.
  const trouble = $derived(guide.tooMuchPower || guide.unholdable || guide.balance === null);
  const why = $derived(
    guide.tooMuchPower
      ? "Even at the minimum the charge keeps climbing, so the beam has to pulse."
      : guide.balance === null
        ? "Even 100% can't raise the charge."
        : "One wave throws the charge further than the green part is wide.",
  );
  const backOff = $derived(guide.tooMuchPower ? (yours.range?.backOff ?? null) : null);
  const fixes = $derived(
    trouble ? alternatives(report, loadout, catalog).filter((a) => improves(a.eval, e)).sort(byOutcome).slice(0, 3) : [],
  );

  // As high as the window allows with everything else still on the screen.
  const barHeight = $derived(Math.round(Math.max(320, Math.min(500, viewHeight - (trouble ? 500 : 420)))));
  const scan = $derived(parseNumber(miningStore.rock.mass, true));
</script>

<svelte:window bind:innerHeight={viewHeight} />

<section class="plan" class:stale={miningStore.solving} aria-label="How to crack it">
  <header>
    <h2 class={tone}>{title}</h2>
    <Pill label={word.word} tone={TONE_PILL[word.tone]} />
    <small>{side}</small>
  </header>
  <Facts {facts} />
  {#if picker}
    <div class="picker">{@render picker()}</div>
  {:else}
    {#if trouble}
      <div class="fix">
        <p>{why}{#if backOff || fixes.length}{" "}These do better:{/if}</p>
        {#if backOff || fixes.length}
          <div>
            {#if backOff}
              <Button variant="secondary" onclick={() => void setDistance(backOff.bestM)}>Back off to {Math.round(backOff.bestM)} m</Button>
            {/if}
            {#each fixes as f (f.key)}
              <Button variant="secondary" onclick={() => void f.apply()}>
                {f.verb === "Add" ? `Bring ${f.name}` : f.name}<b>{pct(f.eval.difficulty?.controlled ?? 0)}</b>
              </Button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
    <div class="body">
      <div class="charge"><ChargeBar {steps} {acts} height={barHeight} /></div>
      <div class="beside">
        {#if ops.length > 1}
          {#if shown}<Waves rows={shown.jumps} {win} />{:else}<Waves total={yours.total} lead={Math.max(0, ops.findIndex((o) => o.lead))} {win} />{/if}
          <Team {catalog} operators={ops} {names} {places} picked={me} onpick={(k) => (miningUi.me = k)} onlead={(i) => void setLead(i)} />
        {:else}
          <Waves rows={guide.jumps} {win} />
        {/if}
      </div>
    </div>
    <div class="mass">
      {#if miningStore.band && scan !== null}
        <MassBand band={miningStore.band} stale={miningStore.bandStale} value={miningStore.massOverride ?? scan} {scan} onchange={setMassOverride} />
      {/if}
    </div>
  {/if}
</section>

<style>
  .plan {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 0.875rem;
  }
  .plan > :global(*) {
    flex: none;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 14px;
    padding: 2px 0 14px;
  }
  h2 {
    margin: 0;
    font-size: 1.875rem;
    line-height: 1.2;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
  }
  small {
    margin-left: auto;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .warn {
    color: var(--warning-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .power {
    color: var(--hue-apricot);
  }
  .faint {
    color: var(--text-strong);
  }
  .picker {
    padding: 16px 0;
  }
  .fix {
    margin-top: 14px;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--warning-tint);
  }
  .fix p {
    margin: 0;
    color: var(--warning-text);
  }
  .fix div {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .fix b {
    font-weight: var(--weight-semibold);
    color: var(--success-text);
  }
  .body {
    display: flex;
    gap: 24px 40px;
    padding-top: 22px;
    transition: opacity var(--transition-fast);
  }
  .stale .body {
    opacity: 0.6;
  }
  .charge {
    flex: 0 0 300px;
    min-width: 0;
  }
  .beside {
    flex: 1;
    min-width: 0;
  }
  /* Its place is kept while the band is worked out. */
  .mass {
    min-height: 80px;
    padding: 26px 0 16px;
  }
  @container (max-width: 599px) {
    .body {
      flex-direction: column;
    }
    .charge {
      flex-basis: auto;
    }
  }
</style>
