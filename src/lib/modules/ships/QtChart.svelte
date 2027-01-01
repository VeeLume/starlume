<script lang="ts">
  // Quantum travel time against distance, from the drive's own travel model
  // (sc-vehicles: the game's spool and acceleration envelope), up to 60 Gm.
  // The figures are those of the marked distance: 32 Gm, or the one under the
  // pointer.
  import type { QuantumView } from "$lib/bindings";

  let { drive }: { drive: QuantumView } = $props();

  const MOST = 60;
  const USUAL = 32;
  // Drawn at the size it has, so the writing is never scaled.
  let W = $state(400);
  const H = 176;
  const LEFT = 34;
  const TOP = 8;
  const BASE = H - 22;
  const X = (gm: number) => LEFT + (gm / MOST) * (W - LEFT - 8);
  const last = $derived(Math.max(...drive.times.map(([, s]) => s)));
  const every = $derived([30, 60, 120, 300, 600].find((s) => last / s <= 4) ?? 1200);
  const yMax = $derived(Math.ceil(last / every) * every);
  const Y = (s: number) => BASE - (s / yMax) * (BASE - TOP);
  const line = $derived(drive.times.map(([gm, s]) => `${X(gm).toFixed(1)},${Y(s).toFixed(1)}`).join(" "));
  const mmss = (s: number) => {
    const t = Math.round(s);
    return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`;
  };
  const ticks = $derived(Array.from({ length: Math.round(yMax / every) }, (_, i) => (i + 1) * every));

  let over = $state<number | null>(null);
  const at = $derived(drive.times[Math.min(drive.times.length - 1, Math.round((over ?? USUAL) * 2))]);

  function move(e: MouseEvent) {
    const x = e.clientX - (e.currentTarget as SVGElement).getBoundingClientRect().left;
    over = Math.min(MOST, Math.max(0, ((x - LEFT) / (W - LEFT - 8)) * MOST));
  }
</script>

<div class="qt" bind:clientWidth={W}>
  <svg width={W} height={H} role="img" aria-label="Quantum travel time against distance" onmousemove={move} onmouseleave={() => (over = null)}>
    {#each ticks as s (s)}
      <line class="grid" x1={LEFT} y1={Y(s)} x2={W - 8} y2={Y(s)}></line>
      <text x={LEFT - 6} y={Y(s) + 4} text-anchor="end">{mmss(s)}</text>
    {/each}
    <line class="ax" x1={LEFT} y1={BASE} x2={W - 8} y2={BASE}></line>
    {#each [0, 20, 40, 60] as gm (gm)}
      <text x={X(gm)} y={H - 5} text-anchor={gm === MOST ? "end" : "middle"}>{gm}{gm === MOST ? " Gm" : ""}</text>
    {/each}
    <polygon class="under" points="{X(0)},{BASE} {line} {X(MOST)},{BASE}"></polygon>
    <polyline class="ln" points={line}></polyline>
    <line class="cross" x1={X(at[0])} y1={Y(at[1])} x2={X(at[0])} y2={BASE}></line>
    <circle class="pt" cx={X(at[0])} cy={Y(at[1])} r="4.5"></circle>
  </svg>
</div>
<dl>
  <div><dd>{at[0]}</dd><dt>Gm</dt></div>
  <div><dd>{mmss(at[1])}</dd><dt>minutes</dt></div>
  <div><dd>{(at[0] * drive.fuelPerGm).toFixed(2)}</dd><dt>SCU fuel</dt></div>
  <div><dd>{drive.rangeGm ? Math.round(drive.rangeGm).toLocaleString("en-US") : "–"}</dd><dt>Gm range</dt></div>
</dl>

<style>
  .qt {
    min-width: 0;
    overflow: hidden;
  }
  svg {
    display: block;
  }
  text {
    font-size: 0.75rem;
    fill: var(--text-dim);
  }
  .ax,
  .grid {
    stroke: color-mix(in oklab, var(--foreground) 16%, transparent);
  }
  .grid {
    stroke-dasharray: 2 4;
  }
  .under {
    fill: color-mix(in oklab, var(--primary) 14%, transparent);
  }
  .ln {
    fill: none;
    stroke: var(--primary);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .cross {
    stroke: color-mix(in oklab, var(--foreground) 55%, transparent);
    stroke-dasharray: 3 3;
  }
  .pt {
    fill: var(--foreground);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
    margin: 8px 0 0;
  }
  dd {
    margin: 0;
    font-size: 1.1875rem;
    line-height: 1.25;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
