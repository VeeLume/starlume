<script lang="ts">
  // Acceleration per direction, normal against boosted (dashed), the figures
  // at the ends of their axes: six around a hexagon, each across from its
  // opposite. Neither nothing nor a 0 is a figure: every ship moves every
  // way, so the data does not say which way a thruster points.
  import type { AccelView } from "$lib/bindings";

  let { normal, boosted }: { normal: AccelView | null; boosted: AccelView | null } = $props();

  const AXES: [keyof AccelView, string, number][] = [
    ["forward", "Forward", 0],
    ["up", "Up", 60],
    ["right", "Right", 120],
    ["backward", "Back", 180],
    ["down", "Down", 240],
    ["left", "Left", 300],
  ];

  const shown = (g: number | undefined) => (g ? g.toFixed(1) : "–");

  let on = $state<number | null>(null);
  const top = $derived(Math.max(1, ...AXES.map(([k]) => Math.max(boosted?.[k] ?? 0, normal?.[k] ?? 0))));
  const pt = (g: number, deg: number) => {
    const r = (g / top) * 92;
    return [100 + Math.sin((deg * Math.PI) / 180) * r, 100 - Math.cos((deg * Math.PI) / 180) * r];
  };
  const poly = (g: (k: keyof AccelView) => number) =>
    AXES.map(([k, , d]) => pt(g(k), d).map((n) => n.toFixed(1)).join(",")).join(" ");
</script>

<div class="rose">
  <svg viewBox="0 0 200 200" role="img" aria-label="Acceleration by direction, normal and boosted">
    <polygon class="ring" points={poly(() => top / 2)}></polygon>
    <polygon class="ring" points={poly(() => top)}></polygon>
    {#each AXES as [, , d], i (d)}
      {@const [x, y] = pt(top, d)}
      <line class="ax" class:on={on === i} x1="100" y1="100" x2={x} y2={y}></line>
    {/each}
    <polygon class="hi" points={poly((k) => boosted?.[k] ?? 0)}></polygon>
    <polygon class="lo" points={poly((k) => normal?.[k] ?? 0)}></polygon>
  </svg>
  {#each AXES as [k, label], i (k)}
    <span class="end {k}" class:on={on === i} onmouseenter={() => (on = i)} onmouseleave={() => (on = null)} role="presentation">
      <small>{label}</small>
      <span class="v"><b>{shown(normal?.[k])}</b><em>{shown(boosted?.[k])}</em></span>
    </span>
  {/each}
</div>

<style>
  .rose {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 170px minmax(0, 1fr);
    grid-template-areas:
      ". forward ."
      "left svg up"
      "down svg right"
      ". backward .";
    grid-template-rows: auto 85px 85px auto;
    gap: 2px 10px;
    align-items: center;
    justify-items: center;
  }
  svg {
    grid-area: svg;
    width: 170px;
    height: 170px;
  }
  .ring,
  .ax {
    fill: none;
    stroke: color-mix(in oklab, var(--foreground) 16%, transparent);
  }
  .ax.on {
    stroke: var(--foreground);
    stroke-width: 1.5;
  }
  .lo {
    fill: color-mix(in oklab, var(--hue-teal) 32%, transparent);
    stroke: var(--hue-teal);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .hi {
    fill: color-mix(in oklab, var(--hue-teal) 9%, transparent);
    stroke: color-mix(in oklab, var(--hue-teal) 70%, transparent);
    stroke-width: 1.5;
    stroke-dasharray: 5 3;
    stroke-linejoin: round;
  }
  .end {
    display: grid;
    line-height: 1.25;
    cursor: default;
  }
  .forward,
  .backward {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .forward {
    grid-area: forward;
  }
  .backward {
    grid-area: backward;
  }
  .up {
    grid-area: up;
  }
  .right {
    grid-area: right;
  }
  .down {
    grid-area: down;
  }
  .left {
    grid-area: left;
  }
  .up,
  .right {
    justify-self: start;
  }
  .down,
  .left {
    justify-self: end;
    text-align: right;
  }
  .left .v,
  .down .v {
    justify-content: flex-end;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .on small {
    color: var(--text-strong);
  }
  .v {
    display: flex;
    align-items: baseline;
    gap: 7px;
    white-space: nowrap;
  }
  b {
    font-size: 1rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  em {
    font-style: normal;
    color: color-mix(in oklab, var(--hue-teal) 80%, var(--foreground));
  }
</style>
