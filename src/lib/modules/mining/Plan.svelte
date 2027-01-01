<script lang="ts">
  // How to crack the rock: the one instruction for the window in large, then the
  // charge bar in steps beside how the simulated tries went (or what one wave
  // does, or each laser's part), and under it the other masses this rock could
  // have. One vocabulary: the climb is "Up to x%", the window "Keep at x%", then
  // Drop to minimum, Cut the beam, It will overcharge. With several lasers the
  // words are the lead's; picking one under Each laser shows its own. A plan
  // that does not work says why, with what would do better.
  import type { Snippet } from "svelte";
  import { Button } from "@veelume/ui";
  import type { LoadoutView, MiningCatalogView, MiningReportView, YourSetupView } from "$lib/bindings";
  import { miningStore, miningUi, parseNumber, setDistance, setLead, setMassOverride } from "$lib/state/mining.svelte";
  import { alternatives, byOutcome, improves } from "./alternatives";
  import ChargeBar from "./ChargeBar.svelte";
  import Choice from "$lib/components/Choice.svelte";
  import Facts, { type Fact } from "./Facts.svelte";
  import MassBand from "./MassBand.svelte";
  import OnRock from "./OnRock.svelte";
  import Result from "./Result.svelte";
  import Team from "./Team.svelte";
  import Waves from "./Waves.svelte";
  import { crackTitle, difficulty, int, operatorNames, operatorPlace, pct, stepLabel, steps as stepsOf } from "./format";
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
  const names = $derived(ops.map((o) => laserNames[o.index] ?? "?"));
  const saved = $derived(miningStore.state?.saved ?? []);
  const places = $derived(
    ops.map((o, i) => {
      if (o.index >= loadout.lasers.length) return "";
      const at = operatorPlace(loadout.lasers, o.index, (id) => saved.find((s) => s.id === id)?.name);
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
  const side = $derived(support ? `${names[me]} stays at this${cutStep ? ` and cuts the beam at step ${stepLabel(cutStep)}` : ""}.` : "");

  /** Beside the open part picker, where the ring has no room. */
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
  // (a slower climb), then modules and a support ship, best first. The gadgets
  // and the crew that help stand with the ship (Helps).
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
    trouble ? alternatives(report, loadout, catalog)
          .filter((a) => (a.group === "Modules" || a.group === "Support") && improves(a.eval, e))
          .sort(byOutcome)
          // One support ship: they differ in their laser only.
          .filter((a, i, l) => l.findIndex((b) => b.name === a.name) === i)
          .slice(0, 3) : [],
  );

  // As high as the window allows with everything else still on the screen.
  const barHeight = $derived(Math.round(Math.max(360, Math.min(760, viewHeight - (trouble ? 480 : 390)))));
  const scan = $derived(parseNumber(miningStore.rock.mass, true));
</script>

<svelte:window bind:innerHeight={viewHeight} />

<section class="plan" class:stale={miningStore.solving} aria-label="How to crack it">
  <header>
    <h2 class={tone}>{title}</h2>
    <span class="word {word.tone}">{word.word}</span>
    {#if side}<p>{side}</p>{/if}
  </header>
  {#if picker}
    <Facts {facts} />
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
              <Button variant="secondary" title={f.group === "Support" ? `${f.name} ${f.kind}` : undefined} onclick={() => void f.apply()}>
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
        <div class="views">
          <Choice
            label="Beside the charge bar"
            options={[
              { value: "result", label: "Result" },
              { value: "waves", label: "Waves" },
              { value: "lasers", label: ops.length > 1 ? "Each laser" : "Laser" },
            ]}
            value={miningUi.tab}
            onchange={(v) => (miningUi.tab = v as typeof miningUi.tab)}
          />
        </div>
        {#if miningUi.tab === "waves"}
          {#if shown || ops.length < 2}<Waves rows={shown?.jumps ?? guide.jumps} {win} />{:else}<Waves total={yours.total} lead={Math.max(0, ops.findIndex((o) => o.lead))} {win} />{/if}
        {:else if miningUi.tab === "lasers"}
          <OnRock {yours} {loadout} />
          {#if ops.length > 1}
            <Team {catalog} operators={ops} {names} {places} picked={me} onpick={(k) => (miningUi.me = k)} onlead={(i) => void setLead(i)} />
          {/if}
        {:else}
          <Result {report} {yours} />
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
    min-height: 100%;
    font-size: 0.875rem;
  }
  .plan > :global(*) {
    flex: none;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 18px;
    padding: 12px 0 22px;
  }
  h2 {
    margin: 0;
    font-size: clamp(1.875rem, 6cqi, 2.875rem);
    line-height: 1.1;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  header p {
    flex: 1 1 240px;
    margin: 0;
    color: var(--text-dim);
  }
  /* How it goes in a word, large enough to stand beside the instruction. */
  .word {
    padding: 0 13px;
    border-radius: 15px;
    font-weight: var(--weight-semibold);
    line-height: 30px;
    background: color-mix(in srgb, currentColor 14%, transparent);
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
  .word.faint {
    color: var(--text-dim);
  }
  .picker {
    padding: 16px 0;
  }
  .fix {
    margin-bottom: 22px;
    padding: 12px 16px;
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
    gap: 24px 28px;
    transition: opacity var(--transition-fast);
  }
  .stale .body {
    opacity: 0.6;
  }
  .charge {
    flex: 0 1 340px;
    min-width: 0;
  }
  .beside {
    flex: 1 1 240px;
    min-width: 0;
  }
  .views {
    margin: 0 0 22px -12px;
  }
  /* Its place is kept while the band is worked out. */
  .mass {
    min-height: 88px;
    margin-top: auto;
    padding: 24px 0;
  }
  @container (max-width: 519px) {
    .body {
      flex-direction: column;
    }
    .charge {
      flex-basis: auto;
    }
  }
</style>
