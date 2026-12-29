<script lang="ts">
  // The navigation plate: where to turn and how far it is, and the parts the
  // player did not leave off. Without a target it is only the height to travel at. When to brake and the ground ahead come up only when they
  // matter; they have places that move nothing else. Sized in px of a 2560x1440 screen times --s, which
  // the host sets.
  import type { OverlayNavView } from "$lib/bindings";
  import { clock, far } from "$lib/maps/star/flight";
  import { arrowOf, brakeOf, countOf, descentOf, downOf, groundIn, heightOf, leadOf, nearOf, overOf, profileOf, SPOT } from "./plate";

  let { view, hidden, left, top, width }: { view: OverlayNavView; hidden: string[]; left: number; top: number; width: number } = $props();

  const W = SPOT.w - 32;
  const H = 72;
  /** The way down leaves room for its two figures beside it. */
  const WD = W - 150;
  const HD = 104;
  const arrow = $derived(arrowOf(view));
  const near = $derived(nearOf(view));
  const shows = (part: string) => !hidden.includes(part);
  const brake = $derived(shows("brake") ? brakeOf(view.stop) : null);
  const height = $derived(shows("height") ? heightOf(view.height) : null);
  const into = $derived(shows("ground") ? groundIn(view, shows("approach")) : null);
  // Ground in the way comes before the way down.
  const approach = $derived(shows("approach") && into === null ? view.approach : null);
  const count = $derived(shows("approach") ? countOf(view) : null);
  const down = $derived(downOf(approach));
  const descent = $derived(down && approach ? descentOf(approach, view.way?.distance ?? 0, WD, HD) : null);
  const landing = $derived(shows("approach") && ["down", "in"].includes(view.approach?.phase ?? ""));
  const profile = $derived(into !== null && view.ahead ? profileOf(view.ahead, view, W, H) : null);
</script>

{#snippet high()}
  <!-- Its place stays when there is no height to say: nothing shifts. -->
  <span class="fact slot">
    <span>Travel height</span>
    <b>
      {#if height?.go}<svg class="go" class:down={height.go === "down"} viewBox="0 0 12 12" role="img" aria-label={height.go === "up" ? "Climb to" : "Go down to"}><path d="M6 1 11 7H7.6V11H4.4V7H1z" /></svg>{/if}{height?.value ?? "–"}
    </b>
  </span>
{/snippet}

{#if view.name === null}
  {#if height}
    <section class="plate alone" style:left="{left + width / 2}px" style:top="{top}px">{@render high()}</section>
  {/if}
{:else}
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
      <!-- Once it is about braking, the height no longer matters. -->
      {#if brake}
        <span class="fact slot t-{brake.tone}"><span>{brake.label}</span><b>{brake.value}</b></span>
      {:else if count}
        <span class="fact slot t-{count.tone}"><span>{count.label}</span><b>{count.value}</b></span>
      {:else if landing && view.approach}
        <span class="fact slot"><span>Over ground</span><b>{overOf(view.approach.over)}</b></span>
      {:else if shows("height")}{@render high()}{/if}
      <span class="fact"><span>Distance</span><b>{near ? "–" : far(view.way.distance)}</b></span>
      <span class="fact"><span>Off by up to</span><b>{view.sure === null ? "–" : far(view.sure)}</b></span>
      {#if shows("arrival")}
        <span class="fact"><span>Arrival</span><b>{near || view.way.arrival === null ? "–" : clock(view.way.arrival)}</b></span>
      {/if}
    {/if}
  </div>
  {#if view.way && brake?.tone === "now"}<span class="brake">Brake</span>
  {:else if down?.go}<span class="brake go-down">Go down</span>{/if}
  {#if down && descent}
    <div class="descent">
      <svg viewBox="0 0 {WD} {HD}" preserveAspectRatio="none" role="img" aria-label="The way down to the target">
        <path class="hills" d={descent.ground} />
        <path class="path" d={descent.path} />
        <path class="flown" class:off={down.off !== null} d={descent.ship} />
        <path class="target" d="M{descent.target} 0V{HD}" />
      </svg>
      <div class="figures">
        <span class="fact" class:t-soon={down.off !== null}>
          <span>Fly</span>
          <b>{#if down.off}<svg class="go" class:down={down.off === "down"} viewBox="0 0 12 12" role="img" aria-label={down.off === "up" ? "Flatter" : "Steeper"}><path d="M6 1 11 7H7.6V11H4.4V7H1z" /></svg>{/if}{down.angle}</b>
        </span>
        <span class="fact" class:t-now={down.fast}><span>{down.speed.label}</span><b>{down.speed.value}</b></span>
      </div>
    </div>
  {/if}
  {#if profile && into !== null}
    <div class="ground">
      <div class="pull"><b>Pull up</b><span>Ground in {far(into)}</span></div>
      <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label="The ground ahead">
        <path class="peaks" d={profile.peaks} />
        <path class="hills" d={profile.ground} />
        {#if profile.target !== null}<path class="target" d="M{profile.target} 0V{H}" />{/if}
        {#if profile.brake !== null && shows("brake")}<path class="stop" d="M{profile.brake} 0V{H}" />{/if}
        <path class="ship" d={profile.ship} />
        {#if profile.hit}<circle cx={profile.hit.x} cy={profile.hit.y} r="6" />{/if}
      </svg>
    </div>
  {/if}
</section>
{/if}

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
  .plate.alone {
    transform: translateX(-50%);
  }
  .alone .fact {
    align-items: center;
  }
  .go {
    display: inline-block;
    width: 0.7em;
    height: 0.7em;
    margin-right: 0.3em;
    fill: var(--primary);
  }
  .go.down {
    transform: rotate(180deg);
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
    fill: var(--primary);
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
  .fact.slot {
    min-width: calc(var(--s) * 92px);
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
    color: var(--warning-text);
  }
  .t-now b {
    color: var(--destructive-text);
  }
  .brake {
    position: absolute;
    left: 50%;
    bottom: 100%;
    transform: translate(-50%, calc(var(--s) * -8px));
    padding: calc(var(--s) * 4px) calc(var(--s) * 22px);
    border-radius: calc(var(--s) * 9px);
    background: var(--destructive);
    color: var(--bg);
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 28px);
    line-height: 1.2;
  }
  .go-down {
    background: var(--primary);
  }
  .t-soon .go {
    fill: currentColor;
  }
  .descent {
    display: flex;
    align-items: stretch;
    gap: calc(var(--s) * 12px);
  }
  .descent > svg {
    flex: 1;
    min-width: 0;
    height: calc(var(--s) * 104px);
    border-radius: calc(var(--s) * 4px);
  }
  .figures {
    width: calc(var(--s) * 138px);
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .path,
  .flown {
    fill: none;
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
  .path {
    stroke: var(--primary);
    stroke-dasharray: 6 4;
  }
  .flown {
    stroke: var(--text-strong);
  }
  .flown.off {
    stroke: var(--warning);
  }
  .pull {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: calc(var(--s) * 6px);
    color: var(--destructive-text);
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
    stroke: var(--destructive);
  }
  .stop {
    stroke: var(--warning);
    stroke-dasharray: 5 4;
  }
  .target {
    stroke: var(--text-strong);
  }
  circle {
    fill: var(--destructive);
  }
</style>
