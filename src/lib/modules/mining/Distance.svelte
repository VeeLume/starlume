<script lang="ts">
  // How far to sit from the rock: your lasers' full power and where it is gone,
  // the reach of an overcharge under it, and the band to sit in where the ship
  // has too much power up close. Drag along the bar to say where you are: the
  // plan follows on release. The switch says where the rock is, since the
  // distance drifts differently when the ship hovers and when the rock turns.
  import type { YourSetupView } from "$lib/bindings";
  import { miningStore, setDistance, setSurface } from "$lib/state/mining.svelte";
  import Choice from "./Choice.svelte";

  let { yours, distance }: { yours: YourSetupView | null; distance: number | null } = $props();

  const range = $derived(yours?.range ?? null);
  const full = $derived(range?.fullM ?? 0);
  const zero = $derived(range?.zeroM ?? 0);
  const back = $derived(range?.backOff ?? null);
  const crack = $derived(yours && yours.blast.cleanMaxM > 0 && yours.blast.cleanClearM > 0 ? yours.blast.cleanClearM : 0);
  const over = $derived(Math.max(0, yours?.blast.fullClearM ?? 0));

  // While dragging, the marker follows the hand; the solve follows on release.
  let drag = $state<number | null>(null);
  const d = $derived(drag ?? distance ?? full);
  const set = $derived(drag !== null || distance !== null);
  const share = $derived(d <= full ? 1 : d >= zero ? 0 : 1 - (d - full) / (zero - full));

  const STEPS = [5, 10, 20, 25, 50, 100, 200];
  const axis = $derived.by(() => {
    const far = Math.max(zero, over, back?.toM ?? 0, distance ?? 0, 1) * 1.08;
    const step = STEPS.find((s) => far / s <= 5) ?? 250;
    return { top: Math.max(step, Math.ceil(far / step) * step), step };
  });
  const ticks = $derived(Array.from({ length: Math.round(axis.top / axis.step) + 1 }, (_, i) => i * axis.step));
  const x = (m: number) => `${(Math.min(Math.max(m, 0), axis.top) / axis.top) * 100}%`;
  const m = (v: number) => `${Math.round(v)} m`;
  const band = $derived(back ? `${Math.round(back.fromM)} to ${Math.round(back.toM)} m` : "");
  const title = $derived(set ? `At ${m(d)}` : back ? `Sit at ${band}` : `Within ${m(full)}`);

  // Only what is off.
  const warnings = $derived.by(() => {
    if (!yours) return [];
    const out: { bad: boolean; text: string }[] = [];
    if (back) {
      if (set && d < back.fromM) out.push({ bad: false, text: `Too much power here. Back off to ${band}.` });
      else if (set && d > back.toM) out.push({ bad: false, text: `Too little power here. Come closer, to ${band}.` });
      else if (back.tight) out.push({ bad: false, text: `A narrow band: your distance can wander ${Math.round(back.marginM)} m either way.` });
    } else if (yours.guide.tooMuchPower) out.push({ bad: false, text: "Too much power at every distance." });
    if (crack > 0 && d < crack) out.push({ bad: true, text: `Even a clean crack reaches you here: ${Math.round(yours.blast.cleanDamage)} damage to your hull.` });
    return out;
  });

  function commit(v: number) {
    drag = null;
    void setDistance(v <= full ? null : Math.round(v * 2) / 2);
  }
</script>

<section>
  <div class="head">
    <h3>Distance</h3>
    <Choice
      small
      label="Where the rock is"
      options={[
        { value: "space", label: "In space" },
        { value: "surface", label: "On a surface" },
      ]}
      value={miningStore.rock.surface ? "surface" : "space"}
      onchange={(v) => setSurface(v === "surface")}
    />
  </div>
  {#if range}
    <div class="at">
      <b>{title}</b>
      {#if set}<span>{Math.round(share * 100)}% power</span>{/if}
      {#if distance !== null}<button type="button" class="link" onclick={() => void setDistance(null)}>Up close again</button>{/if}
    </div>
    <div class="gauge">
      <i class="full" style:width={x(full)}></i>
      <i class="fade" style:left={x(full)} style:width="calc({x(zero)} - {x(full)})"></i>
      {#if over > 0}<i class="blast" style:width={x(over)}></i>{/if}
      {#if crack > 0}<i class="blast sure" style:width={x(crack)}></i>{/if}
      {#if back}<i class="sit" style:left={x(back.fromM)} style:width="calc({x(back.toM)} - {x(back.fromM)})"></i>{/if}
      <i class="you" class:set style:left={x(d)}></i>
      <input
        type="range"
        min="0"
        max={axis.top}
        step="0.5"
        value={d}
        aria-label="Your distance to the rock in metres"
        oninput={(e) => (drag = Number(e.currentTarget.value))}
        onchange={(e) => commit(Number(e.currentTarget.value))}
      />
    </div>
    <div class="axis">
      {#each ticks as t, i (t)}<span class:first={i === 0} class:last={i === ticks.length - 1} style:left={x(t)}>{t}{i === ticks.length - 1 ? " m" : ""}</span>{/each}
    </div>
    <dl>
      <div><dt><i class="k good"></i>Full power</dt><dd>to {m(full)}</dd></div>
      <div><dt><i class="k none"></i>No power</dt><dd>from {m(zero)}</dd></div>
      {#if crack > 0}<div><dt><i class="k sure"></i>A clean crack reaches</dt><dd>{m(crack)}</dd></div>{/if}
      {#if over > 0}<div><dt><i class="k bad"></i>An overcharge reaches</dt><dd>{m(over)}</dd></div>{/if}
    </dl>
    {#each warnings as w (w.text)}<p class:bad={w.bad}>{w.text}</p>{/each}
    {#if back && set && (d < back.fromM || d > back.toM)}
      <button type="button" class="link" onclick={() => void setDistance(back.bestM)}>Sit at {m(back.bestM)}</button>
    {/if}
  {/if}
</section>

<style>
  section {
    margin-top: 20px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
    font-variant-numeric: tabular-nums;
  }
  .head,
  .at {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
  }
  .head {
    align-items: center;
    justify-content: space-between;
  }
  h3 {
    margin: 0;
  }
  .at {
    margin: 8px 0 10px;
  }
  .at b {
    font-size: 1.125rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .at span {
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .at .link {
    margin-left: auto;
  }
  .gauge {
    position: relative;
    height: 22px;
    border-radius: 4px;
    background: var(--muted);
  }
  .gauge i {
    position: absolute;
    top: 0;
    height: 14px;
  }
  .gauge .full {
    left: 0;
    border-radius: 4px 0 0;
    background: color-mix(in srgb, var(--success) 70%, transparent);
  }
  .gauge .fade {
    background: linear-gradient(to right, color-mix(in srgb, var(--success) 70%, transparent), transparent);
  }
  .gauge .blast {
    left: 0;
    top: auto;
    bottom: 0;
    height: 6px;
    border-radius: 0 0 0 4px;
    background: color-mix(in srgb, var(--destructive) 45%, transparent);
  }
  .gauge .sure {
    background: var(--destructive);
  }
  .gauge .sit {
    box-sizing: border-box;
    min-width: 6px;
    border: 2px solid var(--text-strong);
    border-radius: 3px;
  }
  .gauge .you {
    top: -3px;
    width: 4px;
    height: 28px;
    margin-left: -2px;
    border-radius: 2px;
    background: var(--text-dim);
  }
  .gauge .you.set {
    background: var(--text-strong);
  }
  .gauge input {
    position: absolute;
    inset: -4px 0;
    width: 100%;
    height: 30px;
    margin: 0;
    opacity: 0;
    cursor: ew-resize;
  }
  .gauge:focus-within {
    outline: 2px solid var(--primary);
    outline-offset: 4px;
  }
  .axis {
    position: relative;
    height: 18px;
    margin-top: 5px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .axis span {
    position: absolute;
    transform: translateX(-50%);
    white-space: nowrap;
  }
  .axis .first {
    transform: none;
  }
  .axis .last {
    transform: translateX(-100%);
  }
  dl {
    margin: 6px 0 0;
    font-size: 0.8125rem;
  }
  dl div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 26px;
  }
  dt {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-dim);
  }
  dd {
    margin: 0;
    font-weight: 500;
  }
  .k {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .good {
    background: color-mix(in srgb, var(--success) 70%, transparent);
  }
  .none {
    background: color-mix(in srgb, var(--text-dim) 45%, transparent);
  }
  .k.bad {
    background: color-mix(in srgb, var(--destructive) 45%, transparent);
  }
  .k.sure {
    background: var(--destructive);
  }
  p {
    margin: 8px 0 0;
    font-size: 0.8125rem;
    color: var(--warning-text);
  }
  p.bad {
    color: var(--destructive-text);
  }
  .link {
    all: unset;
    font-size: 0.75rem;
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
