<script lang="ts">
  // The navigation plate: where to turn and how far it is, the parts the
  // player picked. When to brake and the ground ahead come up only when they
  // matter; they have places that move nothing else. Sized in px of a 2560x1440 screen times --s, which
  // the host sets.
  import type { OverlayNavView } from "$lib/bindings";
  import { clock, far } from "$lib/maps/star/flight";
  import { arrowOf, brakeOf, groundIn, leadOf, nearOf, profileOf, SPOT } from "./plate";

  let { view, facts, left, top, width }: { view: OverlayNavView; facts: string[]; left: number; top: number; width: number } = $props();

  const W = SPOT.w - 32;
  const H = 72;
  const arrow = $derived(arrowOf(view));
  const near = $derived(nearOf(view));
  const brake = $derived(facts.includes("brake") ? brakeOf(view.stop) : null);
  const into = $derived(facts.includes("ground") ? groundIn(view) : null);
  const profile = $derived(into !== null && view.ahead ? profileOf(view.ahead, view, W, H) : null);
</script>

<section class="plate" style:left="{left}px" style:top="{top}px" style:width="{width}px">
  <div class="row">
    <span class="arrow" class:none={arrow === null}>
      <svg viewBox="-12 -12 24 24" aria-hidden="true" style:transform="rotate({arrow ?? 0}deg)"><path d="M0-10 7.5 9 0 4.5-7.5 9z" /></svg>
    </span>
    <span class="to">
      <span class="name">{view.name}</span>
      <b>{leadOf(view)}</b>
    </span>
    {#if view.way}
      {#if brake}
        <span class="fact t-{brake.tone}"><span>{brake.label}</span><b>{brake.value}</b></span>
      {/if}
      <span class="fact"><span>Distance</span><b>{near ? "–" : far(view.way.distance)}</b></span>
      <span class="fact"><span>Off by up to</span><b>{view.sure === null ? "–" : far(view.sure)}</b></span>
      {#if facts.includes("arrival")}
        <span class="fact"><span>Arrival</span><b>{near || view.way.arrival === null ? "–" : clock(view.way.arrival)}</b></span>
      {/if}
    {/if}
  </div>
  {#if view.way && brake?.tone === "now"}<span class="brake">Brake</span>{/if}
  {#if profile && into !== null}
    <div class="ground">
      <div class="pull"><b>Pull up</b><span>Ground in {far(into)}</span></div>
      <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label="The ground ahead">
        <path class="peaks" d={profile.peaks} />
        <path class="hills" d={profile.ground} />
        {#if profile.target !== null}<path class="target" d="M{profile.target} 0V{H}" />{/if}
        {#if profile.brake !== null && facts.includes("brake")}<path class="stop" d="M{profile.brake} 0V{H}" />{/if}
        <path class="ship" d={profile.ship} />
        {#if profile.hit}<circle cx={profile.hit.x} cy={profile.hit.y} r="6" />{/if}
      </svg>
    </div>
  {/if}
</section>

<style>
  .plate {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 10px);
    padding: calc(var(--s) * 12px) calc(var(--s) * 16px);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    border-radius: calc(var(--s) * 9px);
    color: var(--text);
    font-family: var(--font-body);
    pointer-events: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 18px);
  }
  .arrow svg {
    display: block;
    width: calc(var(--s) * 38px);
    height: calc(var(--s) * 38px);
    fill: var(--accent);
  }
  .arrow.none svg {
    fill: var(--text-faint);
  }
  .to {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(var(--s) * 14px);
    color: var(--text-dim);
  }
  .to b {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 26px);
    line-height: 1.15;
    white-space: nowrap;
    color: var(--text-strong);
  }
  .fact {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    /* The figures change several times a second: nothing shifts. */
    min-width: calc(var(--s) * 78px);
  }
  .fact span {
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .fact b {
    font-family: var(--font-mono);
    font-weight: 500;
    font-size: calc(var(--s) * 20px);
    line-height: 1.35;
    white-space: nowrap;
    color: var(--text);
  }
  .t-soon b {
    color: var(--warn);
  }
  .t-now b {
    color: var(--bad);
  }
  .brake {
    position: absolute;
    left: 50%;
    bottom: 100%;
    transform: translate(-50%, calc(var(--s) * -8px));
    padding: calc(var(--s) * 4px) calc(var(--s) * 22px);
    border-radius: calc(var(--s) * 9px);
    background: var(--bad);
    color: var(--bg);
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 28px);
    line-height: 1.2;
  }
  .pull {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: calc(var(--s) * 6px);
    color: var(--bad);
  }
  .pull b {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 24px);
    line-height: 1.2;
  }
  .pull span {
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 18px);
  }
  .ground svg {
    display: block;
    width: 100%;
    height: calc(var(--s) * 72px);
    border-radius: calc(var(--s) * 4px);
  }
  .peaks {
    fill: color-mix(in srgb, var(--text) 14%, transparent);
  }
  .hills {
    fill: color-mix(in srgb, var(--text) 30%, transparent);
  }
  .ship,
  .stop,
  .target {
    fill: none;
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .ship {
    stroke: var(--bad);
  }
  .stop {
    stroke: var(--warn);
    stroke-dasharray: 5 4;
  }
  .target {
    stroke: var(--text-strong);
  }
  circle {
    fill: var(--bad);
  }
</style>
