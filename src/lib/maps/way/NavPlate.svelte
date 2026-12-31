<script lang="ts">
  // The course over the game: where to turn, how far it is, and the parts the
  // player did not leave off. Without a target it is only the height to travel
  // at. The way down and the ground ahead come up when they matter; they stand
  // below and move nothing else. When it is time to brake or to go down a sign
  // of its own says so (calls.ts), so `warned` keeps it out of here. Sizes as in
  // $lib/overlay/glass.css.
  import type { OverlayNavView } from "$lib/bindings";
  import { clock, far } from "$lib/maps/star/flight";
  import { arrowOf, brakeOf, countOf, descentOf, downOf, groundIn, heightOf, leadOf, nearOf, overOf, profileOf, sureOf, WIDE } from "./plate";

  let { view, hidden, warned = [] }: { view: OverlayNavView; hidden: string[]; warned?: string[] } = $props();

  const W = WIDE - 44;
  const H = 84;
  /** The way down leaves room for its two figures beside it. */
  const WD = W - 130;
  const HD = 104;
  const shows = (part: string) => !hidden.includes(part);
  const arrow = $derived(arrowOf(view));
  const near = $derived(nearOf(view));
  const braking = $derived(brakeOf(view.stop));
  const brake = $derived(braking?.tone === "now" && warned.includes("brake") ? null : braking);
  const height = $derived(shows("height") ? heightOf(view.height) : null);
  const into = $derived(shows("ground") ? groundIn(view, shows("approach")) : null);
  // Ground in the way comes before the way down.
  const approach = $derived(shows("approach") && into === null ? view.approach : null);
  const count = $derived(shows("approach") ? countOf(view) : null);
  const down = $derived(downOf(approach));
  const descent = $derived(down && approach ? descentOf(approach, view.way?.distance ?? 0, WD, HD) : null);
  const landing = $derived(["down", "in"].includes(view.approach?.phase ?? ""));
  const profile = $derived(into !== null && view.ahead ? profileOf(view.ahead, view, W, H) : null);
</script>

{#snippet way(go: "up" | "down", label: string)}
  <svg class="go" class:turned={go === "down"} viewBox="0 0 12 12" role="img" aria-label={label}><path d="M6 1 11 7H7.6V11H4.4V7H1z" /></svg>
{/snippet}
{#snippet high()}
  <!-- Its place stays when there is no height to say: nothing shifts. -->
  <span class="ov-f">
    <b>{#if height?.go}{@render way(height.go, height.go === "up" ? "Climb to" : "Go down to")}{/if}{height?.value ?? "–"}</b>
    <small>fly at</small>
  </span>
{/snippet}

{#if view.name === null}
  <div class="alone">
    <span class="ov-lead small">{#if height?.go}{@render way(height.go, height.go === "up" ? "Climb to" : "Go down to")}{/if}{height?.value ?? "–"}</span>
    <small>fly at</small>
  </div>
{:else}
  <div class="plate">
    <div class="top">
      <svg class="arrow" class:none={arrow === null} viewBox="-12 -12 24 24" aria-hidden="true" style:transform="rotate({arrow ?? 0}deg)"><path d="M0-10 7.5 9 0 4.5-7.5 9z" /></svg>
      <span class="to"><span class="ov-lead">{leadOf(view)}</span><small>{view.name}</small></span>
      {#if view.way}
        {#if brake}
          <span class="ov-f t-{brake.tone}"><b>{brake.value}</b><small>{brake.label}</small></span>
        {:else if count}
          <span class="ov-f t-{count.tone}"><b>{count.value}</b><small>{count.label}</small></span>
        {:else if landing && view.approach}
          <span class="ov-f"><b>{overOf(view.approach.over)}</b><small>over ground</small></span>
        {:else if shows("height")}{@render high()}{/if}
        {#if shows("arrival")}
          <span class="ov-f"><b>{near || view.way.arrival === null ? "–" : clock(view.way.arrival)}</b><small>arrival</small></span>
        {/if}
        <span class="ov-f far">
          <b>{near ? "–" : far(view.way.distance)}</b><small>{shows("sure") ? sureOf(view.way.distance, view.sure) : "to go"}</small>
        </span>
      {/if}
    </div>
    {#if down && descent}
      <div class="chart down">
        <svg viewBox="0 0 {WD} {HD}" preserveAspectRatio="none" role="img" aria-label="The way down to the target">
          <path class="hill" d={descent.ground} />
          <path class="way" d={descent.path} />
          <path class="ship" class:off={down.off !== null} d={descent.ship} />
          <path class="aim" d="M{descent.target} 0V{HD}" />
        </svg>
        <div class="figures">
          <span class="ov-f" class:t-soon={down.off !== null}>
            <b>{#if down.off}{@render way(down.off, down.off === "up" ? "Flatter" : "Steeper")}{/if}{down.angle}</b><small>fly</small>
          </span>
          <span class="ov-f" class:t-now={down.fast}><b>{down.speed.value}</b><small>{down.speed.label}</small></span>
        </div>
      </div>
    {:else if profile && into !== null}
      <div class="chart">
        <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label="The ground ahead">
          <path class="peaks" d={profile.peaks} />
          <path class="hill" d={profile.ground} />
          {#if profile.target !== null}<path class="aim" d="M{profile.target} 0V{H}" />{/if}
          {#if profile.brake !== null}<path class="stop" d="M{profile.brake} 0V{H}" />{/if}
          <path class="hit" d={profile.ship} />
          {#if profile.hit}<circle cx={profile.hit.x} cy={profile.hit.y} r="6" />{/if}
        </svg>
      </div>
    {/if}
  </div>
{/if}

<style>
  .plate {
    padding: calc(var(--s) * 16px) calc(var(--s) * 22px);
  }
  .top {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 20px);
  }
  .alone {
    display: flex;
    align-items: baseline;
    gap: calc(var(--s) * 10px);
    padding: calc(var(--s) * 10px) calc(var(--s) * 18px);
  }
  .arrow {
    flex: none;
    width: calc(var(--s) * 48px);
    height: calc(var(--s) * 48px);
    fill: var(--primary);
    filter: drop-shadow(0 0 calc(var(--s) * 5px) color-mix(in srgb, var(--primary) 60%, transparent));
  }
  .arrow.none {
    fill: var(--faint);
    filter: none;
  }
  .to {
    flex: 1;
    min-width: 0;
  }
  .to small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: calc(var(--s) * 4px);
    font-size: calc(var(--s) * 18px);
  }
  /* The figures change several times a second: nothing shifts. */
  .ov-f {
    align-items: flex-end;
    min-width: calc(var(--s) * 92px);
  }
  .ov-f b {
    line-height: calc(var(--s) * 36px);
  }
  .far {
    min-width: calc(var(--s) * 128px);
  }
  .far b {
    font-size: calc(var(--s) * 30px);
  }
  .go {
    display: inline-block;
    width: 0.62em;
    height: 0.62em;
    margin-right: 0.25em;
    fill: var(--primary-text);
  }
  .turned {
    transform: rotate(180deg);
  }
  .t-soon b {
    color: var(--warning-text);
  }
  .t-soon .go {
    fill: currentColor;
  }
  .t-now b {
    color: var(--destructive-text);
  }
  .chart {
    position: relative;
    margin-top: calc(var(--s) * 14px);
  }
  .chart > svg {
    display: block;
    width: 100%;
    height: calc(var(--s) * 84px);
  }
  .chart.down {
    display: grid;
    grid-template-columns: minmax(0, 1fr) calc(var(--s) * 110px);
    gap: calc(var(--s) * 20px);
  }
  .down > svg {
    height: calc(var(--s) * 104px);
  }
  .figures {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .figures b {
    line-height: calc(var(--s) * 28px);
  }
  .figures small {
    line-height: calc(var(--s) * 18px);
  }
  .chart > svg path {
    fill: none;
    stroke-width: calc(var(--s) * 2.5px);
    vector-effect: non-scaling-stroke;
  }
  .chart > svg .hill {
    fill: color-mix(in srgb, var(--foreground) 14%, transparent);
    stroke: color-mix(in srgb, var(--foreground) 60%, transparent);
  }
  .chart > svg .peaks {
    fill: color-mix(in srgb, var(--foreground) 10%, transparent);
  }
  .way {
    stroke: var(--primary);
    stroke-dasharray: 7 5;
  }
  .ship,
  .aim {
    stroke: var(--foreground);
  }
  .ship.off,
  .stop {
    stroke: var(--warning);
  }
  .stop {
    stroke-dasharray: 5 4;
  }
  .hit {
    stroke: var(--destructive);
  }
  circle {
    fill: var(--destructive);
  }
</style>
