<script lang="ts">
  // "If it weighed": how the loadout fares along the mass axis for the scanned
  // composition; drag anywhere to try that mass. Where the simulated
  // player decides, the band shades by the share of tries that crack
  // without losing a piece, hard → manageable → easy with the class
  // colours as anchors (20 / 50 / 80 %), blending from slice to slice: the
  // 1 % throttle steps make that share ripple from one mass to the next,
  // which hard class blocks showed as stripes. Too much power and can't
  // break are decided exactly and stay solid. The scanned mass is the
  // dotted line.
  import type { BandSegmentView, MassBandView } from "$lib/bindings";
  import { CLASSES } from "./format";

  let {
    band,
    stale = false,
    value,
    scan,
    onchange,
  }: {
    band: MassBandView;
    /** Computed for another rock or loadout: the current one is on its way. */
    stale?: boolean;
    value: number;
    scan: number;
    /** null: back to the scanned mass. */
    onchange: (mass: number | null) => void;
  } = $props();

  const hueOf = (id: string) => CLASSES.find((c) => c.id === id)?.hue ?? "var(--text-faint)";
  /** A simulated share as a colour between the class anchors. A window
   *  too narrow to rate easy stays short of the easy green. */
  function shareColour(seg: BandSegmentView): string {
    const v = Math.max(0, Math.min(1, seg.class === "manageable" ? Math.min(seg.share ?? 0, 0.79) : (seg.share ?? 0)));
    const mix = (a: string, b: string, t: number) => `color-mix(in srgb, ${b} ${Math.round(t * 100)}%, ${a})`;
    const c =
      v <= 0.2 ? "var(--destructive)" : v < 0.5 ? mix("var(--destructive)", "var(--warning)", (v - 0.2) / 0.3) : v < 0.8 ? mix("var(--warning)", "var(--success)", (v - 0.5) / 0.3) : "var(--success)";
    return `color-mix(in srgb, ${c} 70%, transparent)`;
  }
  const solid = (seg: BandSegmentView) => `color-mix(in srgb, ${hueOf(seg.class)} 70%, transparent)`;
  const pct = (m: number) => (Math.min(Math.max(m, 0), band.top) / band.top) * 100;
  // One gradient over the rail: a stop at each simulated slice's centre (so
  // neighbours blend), hard stops at the edges of decided stretches.
  const gradient = $derived.by(() => {
    const segs = band.segments;
    const stops: string[] = [];
    segs.forEach((seg, i) => {
      if (seg.share === null) {
        stops.push(`${solid(seg)} ${pct(seg.from)}%`, `${solid(seg)} ${pct(seg.to)}%`);
        return;
      }
      const c = shareColour(seg);
      if (i === 0 || segs[i - 1].share === null) stops.push(`${c} ${pct(seg.from)}%`);
      stops.push(`${c} ${pct((seg.from + seg.to) / 2)}%`);
      if (i === segs.length - 1 || segs[i + 1].share === null) stops.push(`${c} ${pct(seg.to)}%`);
    });
    return stops.length ? `linear-gradient(to right, ${stops.join(", ")})` : "none";
  });
  // What the marker stands on.
  const under = $derived(band.segments.find((seg) => value >= seg.from && value < seg.to) ?? band.segments.at(-1) ?? null);
  const moved = $derived(Math.round(value) !== Math.round(scan));
  const TONES: Record<string, string> = { tooMuchPower: "power", easy: "good", manageable: "warn", hard: "bad", impossible: "dim" };
  const says = $derived.by(() => {
    if (!moved) return { text: "as it is", tone: "dim" };
    if (stale || !under) return { text: "", tone: "dim" };
    if (under.share !== null) return { text: `${Math.round(under.share * 100)}% clean cracks`, tone: TONES[under.class] };
    const label = CLASSES.find((c) => c.id === under.class)?.label ?? "";
    return { text: label.charAt(0).toUpperCase() + label.slice(1), tone: TONES[under.class] };
  });
  const at = (m: number) => `${(Math.min(Math.max(m, 0), band.top) / band.top) * 100}%`;
  const step = $derived(band.top / 400);
  const ticks = $derived.by(() => {
    // 1, 2 or 5 times a power of ten, about eight along the axis (the
    // backend ends the axis on this step: solve::axis_step)
    const raw = Math.max(band.top / 8, 1);
    const ten = 10 ** Math.floor(Math.log10(raw));
    const unit = [1, 2, 5, 10].map((k) => k * ten).find((s) => s >= raw - 1e-6) ?? 10 * ten;
    const out: number[] = [];
    for (let t = 0; t <= band.top + 1; t += unit) out.push(t);
    return out;
  });
  const label = (t: number) => (t === 0 ? "0" : `${+(t / 1000).toFixed(1)}k`);
  const fmt = (m: number) => `${Math.round(m).toLocaleString("en-US")} t`;
</script>

<section aria-busy={stale}>
  <div class="head">
    <h3>If it weighed</h3>
    <b>{fmt(value)}</b>
    <span class={says.tone}>{says.text}</span>
    {#if moved}<button type="button" onclick={() => onchange(null)}>Back to the scan</button>{/if}
  </div>
  <div class="track" class:stale>
    <i class="rail" style:background-image={gradient}></i>
    <i class="scan" style:left={at(scan)}></i>
    <i class="mark" style:left={at(value)}></i>
    <input
      type="range"
      min="0"
      max={band.top}
      {step}
      value={Math.min(value, band.top)}
      aria-label="A mass to try, in tonnes"
      oninput={(e) => onchange(Number(e.currentTarget.value))}
    />
  </div>
  <div class="axis">
    {#each ticks as t, i (t)}
      <span class:first={i === 0} class:last={i === ticks.length - 1} style:left={at(t)}>{label(t)}{i === ticks.length - 1 ? " t" : ""}</span>
    {/each}
  </div>
</section>

<style>
  section {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-height: 22px;
    margin-bottom: 8px;
  }
  h3 {
    margin: 0;
  }
  .head b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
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
  .dim {
    color: var(--text-dim);
  }
  button {
    all: unset;
    margin-left: auto;
    font-size: 0.75rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  button:hover {
    text-decoration: underline;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .track {
    position: relative;
    height: 28px;
  }
  .track:focus-within {
    outline: 2px solid var(--primary);
    outline-offset: 3px;
    border-radius: 4px;
  }
  .rail {
    position: absolute;
    inset: 9px 0;
    border-radius: 4px;
    background-color: var(--muted);
    transition: opacity 0.15s;
  }
  .stale .rail {
    opacity: 0.35;
  }
  .scan {
    position: absolute;
    top: 4px;
    bottom: 4px;
    border-left: 2px dotted var(--text-strong);
    opacity: 0.7;
  }
  .mark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 4px;
    margin-left: -2px;
    border-radius: 2px;
    background: var(--text-strong);
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: ew-resize;
  }
  .axis {
    position: relative;
    height: 18px;
    margin-top: 4px;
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
</style>
