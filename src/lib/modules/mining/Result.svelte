<script lang="ts">
  // How the simulated tries went, in one ring: clean cracks green, overcharges
  // red, the rest ran out of time. Beside the time and the ore that is left
  // only what stands in the way, and how far to sit.
  import type { MiningReportView, YourSetupView } from "$lib/bindings";
  import { miningStore } from "$lib/state/mining.svelte";
  import Distance from "./Distance.svelte";
  import { int, ownLasers, pct } from "./format";
  import { TIPS } from "./words";

  let { report, yours }: { report: MiningReportView; yours: YourSetupView } = $props();

  const e = $derived(yours.eval);
  const d = $derived(e.difficulty);
  const clean = $derived((d?.controlled ?? 0) * 100);
  const over = $derived((d?.overcharged ?? 0) * 100);
  const tone = $derived(!d || d.controlled < 0.5 ? "bad" : d.controlled < 0.8 ? "warn" : "good");
  const tip = $derived(
    d ? `${TIPS.clean} ${over >= 0.5 ? `${Math.round(over)} overcharged it.` : "None overcharged it."}` : "Your lasers never bring the charge up to the green part.",
  );
  const distance = $derived(ownLasers(miningStore.loadout).find((l) => l.distanceM !== null)?.distanceM ?? null);

  const figures = $derived([
    ...(d
      ? [
          ...(d.medianTimeS === null ? [] : [{ value: `${Math.round(d.medianTimeS)} s`, label: "to crack it", tip: TIPS.time, bad: false }]),
          ...(e.oreKept === null ? [] : [{ value: pct(e.oreKept), label: "of the ore kept", tip: TIPS.kept, bad: e.oreKept < 0.9 }]),
        ]
      : [{ value: int(Math.max(0, e.need - e.power)), label: "power missing", tip: TIPS.power, bad: true }]),
    ...(e.margin < 1 ? [{ value: `${int(e.margin * report.rock.mass)} t`, label: "is the heaviest you break", tip: TIPS.heaviest, bad: false }] : []),
  ]);
</script>

<div class="result">
  <div class="tries" style:--clean="{clean}%" style:--over="{clean + over}%" data-tip={tip}>
    <div><b class={tone}>{Math.round(clean)}%</b><span>clean cracks</span></div>
  </div>
  <dl>
    {#each figures as f (f.label)}
      <div><dd class:bad={f.bad}>{f.value}</dd><dt><span data-tip={f.tip}>{f.label}</span></dt></div>
    {/each}
  </dl>
  <Distance {yours} {distance} />
</div>

<style>
  .result {
    display: flex;
    flex-direction: column;
    gap: 26px;
    font-variant-numeric: tabular-nums;
  }
  .tries {
    position: relative;
    display: grid;
    place-items: center;
    width: 208px;
    height: 208px;
    border-radius: 50%;
    background: conic-gradient(
      var(--success) 0 var(--clean),
      color-mix(in srgb, var(--destructive) 80%, var(--background)) var(--clean) var(--over),
      color-mix(in srgb, var(--text-faint) 35%, var(--background)) var(--over) 100%
    );
  }
  .tries::before {
    content: "";
    position: absolute;
    inset: 20px;
    border-radius: 50%;
    background: var(--background);
  }
  .tries > div {
    position: relative;
    text-align: center;
  }
  .tries b {
    display: block;
    font: 700 2.875rem / 1 var(--font-display);
  }
  .tries span,
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .tries span {
    display: block;
    margin-top: 6px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 12px 36px;
    margin: 0;
  }
  dl > div {
    display: flex;
    flex-direction: column;
  }
  dd {
    margin: 0;
    font-size: 1.375rem;
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
  }
  dt span {
    border-bottom: 1px dotted color-mix(in srgb, var(--text-dim) 55%, transparent);
    cursor: help;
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
</style>
