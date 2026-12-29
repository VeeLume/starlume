<script lang="ts" module>
  /** What the chart can show, over the same days. */
  export const MEASURES = ["balance", "played", "missions", "hourly", "fights"] as const;
  export type Measure = (typeof MEASURES)[number];
</script>

<script lang="ts">
  // One measure over a timeframe. The balance is a line; everything else is
  // a bar per day with the trend drawn through it. The time played stays
  // under it as a strip, because every other figure depends on it.
  //
  // Hovering a day says its figures in the line above the chart, which is
  // always there: nothing opens, moves or resizes.
  import GraphTip, { type Reading } from "./GraphTip.svelte";
  import { amount, day, signed } from "./model";
  import { balanceLine, compact, hours, perHour, tipAt, trend, type Bucket, type Stretch } from "./stretch";

  let {
    stretch,
    measure,
    onpick,
  }: {
    stretch: Stretch;
    measure: Measure;
    /** A day was clicked. */
    onpick: (from: number) => void;
  } = $props();

  // SVG user units; the drawing is stretched to the box.
  const W = 1000;
  const H = 150;
  /** Buckets the trend averages over: a week of days, a month of weeks. */
  const TREND = { day: 7, week: 4, month: 3 } as const;

  const line = $derived(balanceLine(stretch.balance, stretch.from, stretch.to, W, H));

  const valueOf = (b: Bucket): number | null =>
    measure === "played"
      ? b.played
      : measure === "missions"
        ? b.missions
        : measure === "fights"
          ? b.destroyed
          : perHour(b);
  /** A day without a session has no value: the trend skips it instead of
   *  falling to zero. */
  const values = $derived(stretch.buckets.map((b) => (b.sessions > 0 ? valueOf(b) : null)));
  const max = $derived(Math.max(1, ...values.map((v) => v ?? 0)));
  /** An average as long as the whole chart says nothing. */
  const averaged = $derived(stretch.buckets.length >= 2 * TREND[stretch.unit]);
  const through = $derived(averaged ? trend(values, TREND[stretch.unit]) : []);
  const trendPath = $derived.by(() => {
    let path = "";
    through.forEach((v, i) => {
      if (v === null) return;
      const x = ((i + 0.5) / through.length) * W;
      path += `${path ? "L" : "M"}${x.toFixed(1)} ${(H - (v / max) * H).toFixed(1)} `;
    });
    return path;
  });
  const most = $derived(Math.max(1, ...stretch.buckets.map((b) => b.played)));

  const counted = $derived(measure === "missions" || measure === "fights");
  const label = (v: number) => (measure === "played" ? hours(v) : measure === "hourly" ? compact(v) : amount(v));
  const scale = $derived(
    measure === "balance"
      ? line
        ? line.max === line.min
          ? [{ at: 0.5, text: compact(line.max) }]
          : [
              { at: 0, text: compact(line.max) },
              { at: 1, text: compact(line.min) },
            ]
        : []
      : [
          { at: 0, text: label(max) },
          // Half of an odd count is no count: that line stays away.
          ...(counted && max % 2 ? [] : [{ at: 0.5, text: label(max / 2) }]),
        ],
  );

  // At most seven dates under the chart, each at its column's middle.
  const dates = $derived.by(() => {
    const n = stretch.buckets.length;
    const every = Math.max(1, Math.ceil(n / 7));
    return stretch.buckets.flatMap((b, i) =>
      (n - 1 - i) % every === 0
        ? [{ at: (i + 0.5) / n, text: new Date(b.from).toLocaleDateString([], { day: "numeric", month: "short" }) }]
        : [],
    );
  });

  let plot = $state<HTMLElement | null>(null);
  let hovered = $state<number | null>(null);
  const over = $derived(hovered === null ? null : (stretch.buckets[hovered] ?? null));
  const spanLabel = (b: Bucket) =>
    stretch.unit === "day"
      ? new Date(b.from).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })
      : stretch.unit === "week"
        ? `Week of ${day(b.from)}`
        : new Date(b.from).toLocaleDateString([], { month: "long", year: "numeric" });

  const UNIT = {
    played: ["played", "played"],
    missions: ["mission", "missions"],
    hourly: ["aUEC an hour", "aUEC an hour"],
    fights: ["destroyed", "destroyed"],
  } as const;
  /** What the tip says at a share of the width: the balance there, or the
   *  value of the bar's day. */
  function read(pos: number): Reading | null {
    if (measure === "balance") return tipAt(stretch.balance, stretch.from, stretch.to, pos);
    const n = stretch.buckets.length;
    const i = Math.min(n - 1, Math.floor(pos * n));
    const b = stretch.buckets[i];
    if (!b) return null;
    const v = values[i];
    if (v === null) {
      const why = b.sessions > 0 ? "No balance read" : "Not played";
      return { value: why, unit: "", when: spanLabel(b), dot: null };
    }
    return {
      value: measure === "played" ? hours(v) : Math.round(v),
      unit: UNIT[measure][v === 1 ? 0 : 1],
      when: spanLabel(b),
      dot: null,
    };
  }
</script>

<div class="chart m-{measure}">
  <p class="read" aria-live="off">
    {#if over}
      <b>{spanLabel(over)}</b>
      {#if over.sessions > 0}
        <span>{hours(over.played)} played</span>
        <span>{over.missions} missions</span>
        <span>{over.destroyed} destroyed</span>
        {#if over.tracked > 0}
          <span class="mono" class:plus={over.net > 0}>{signed(over.net)}</span>
        {/if}
      {:else}
        <span>not played</span>
      {/if}
    {:else}
      <b>{day(stretch.from)}</b><span>to {day(stretch.to - 1)}</span>
      {#if measure !== "balance" && averaged}
        <span class="key"><i></i>average over {TREND[stretch.unit]} {stretch.unit}s</span>
      {/if}
    {/if}
  </p>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="plot" bind:this={plot} onpointerleave={() => (hovered = null)}>
    <div class="draw">
      {#each scale as s (s.at)}
        <span class="rule" style:top="{s.at * 100}%"></span>
        <span class="val" style:top="{s.at * 100}%">{s.text}</span>
      {/each}
      {#if measure === "balance"}
        {#if line}
          <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
            <defs>
              <linearGradient id="ss-fill" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" class="top" />
                <stop offset="1" class="bottom" />
              </linearGradient>
            </defs>
            <path class="area" d={line.area} fill="url(#ss-fill)" />
            <path class="line" d={line.line} />
          </svg>
          <i class="end" style:left="{(line.end.x / W) * 100}%" style:top="{(line.end.y / H) * 100}%"></i>
        {:else}
          <p class="nothing">No balance was read in this time. It comes with the game's telemetry.</p>
        {/if}
      {:else}
        <div class="bars">
          {#each stretch.buckets as b, i (b.from)}
            <span class:on={hovered === i} style:height="{((values[i] ?? 0) / max) * 100}%"></span>
          {/each}
        </div>
        <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
          <path class="trend" d={trendPath} />
        </svg>
      {/if}
      <GraphTip host={plot} {read} />
    </div>
    {#if measure !== "played"}
      <div class="bars strip" aria-hidden="true">
        {#each stretch.buckets as b, i (b.from)}
          <span class:on={hovered === i} style:height="{(b.played / most) * 100}%"></span>
        {/each}
      </div>
    {:else}
      <div class="strip"></div>
    {/if}
    <div class="dates" aria-hidden="true">
      {#each dates as d (d.at)}<span style:left="{d.at * 100}%">{d.text}</span>{/each}
    </div>
    <div class="hits">
      {#each stretch.buckets as b, i (b.from)}
        <button
          type="button"
          tabindex={b.sessions > 0 ? 0 : -1}
          aria-label="{spanLabel(b)}, {hours(b.played)} played, {b.missions} missions, {signed(b.net)} aUEC"
          onpointerenter={() => (hovered = i)}
          onfocus={() => (hovered = i)}
          onblur={() => (hovered = null)}
          onclick={() => b.sessions > 0 && onpick(b.from)}
        ></button>
      {/each}
    </div>
  </div>
</div>

<style>
  .chart {
    --ink: var(--primary);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .m-played {
    --ink: var(--hue-sky);
  }
  .m-missions {
    --ink: var(--hue-rose);
  }
  .m-hourly {
    --ink: var(--hue-sand);
  }
  .m-fights {
    --ink: var(--hue-apricot);
  }
  .read {
    display: flex;
    align-items: baseline;
    gap: 4px 16px;
    height: 1.4em;
    margin: 0;
    font-size: var(--text-small);
    line-height: 1.4;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
  }
  .read b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .read .mono {
    font-family: var(--font-mono);
    color: var(--text);
  }
  .read .plus {
    color: var(--success-text);
  }
  .key {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin-left: auto;
    color: var(--text-faint);
  }
  .key i {
    width: 16px;
    border-top: 2px solid var(--ink);
  }
  .plot {
    position: relative;
    /* The scale's figures stand in here, clear of the drawing. */
    padding-right: 46px;
  }
  .draw {
    position: relative;
    height: 150px;
  }
  .draw svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .rule {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 1px solid color-mix(in srgb, var(--text) 7%, transparent);
  }
  .val {
    position: absolute;
    right: -46px;
    width: 40px;
    transform: translateY(-50%);
    font-family: var(--font-mono);
    font-size: 0.66rem;
    color: var(--text-faint);
    white-space: nowrap;
  }
  .top {
    stop-color: color-mix(in srgb, var(--ink) 34%, transparent);
  }
  .bottom {
    stop-color: color-mix(in srgb, var(--ink) 3%, transparent);
  }
  .line,
  .trend {
    fill: none;
    stroke: var(--ink);
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
    vector-effect: non-scaling-stroke;
  }
  .end {
    position: absolute;
    width: 9px;
    height: 9px;
    margin: -4.5px 0 0 -4.5px;
    border-radius: 50%;
    background: var(--ink);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--ink) 24%, transparent);
  }
  .bars {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: flex-end;
  }
  .bars span {
    flex: 1 1 0;
    min-width: 0;
    /* The gap between two bars, at any width. */
    border-inline: 1px solid transparent;
    border-radius: 3px 3px 0 0;
    background: color-mix(in srgb, var(--ink) 38%, transparent) padding-box;
  }
  .bars span.on {
    background-color: color-mix(in srgb, var(--ink) 70%, transparent);
  }
  .strip {
    position: relative;
    height: 26px;
    margin-top: 10px;
  }
  .strip span {
    background-color: color-mix(in srgb, var(--text) 16%, transparent);
  }
  .strip span.on {
    background-color: color-mix(in srgb, var(--text) 40%, transparent);
  }
  .dates {
    position: relative;
    height: 16px;
    margin-top: 6px;
    font-size: 0.68rem;
    color: var(--text-faint);
  }
  .dates span {
    position: absolute;
    transform: translateX(-50%);
    white-space: nowrap;
  }
  .hits {
    position: absolute;
    inset: 0 46px 0 0;
    display: flex;
  }
  .hits button {
    flex: 1 1 0;
    min-width: 0;
    padding: 0;
    border: 0;
    border-radius: 3px;
    background: none;
    cursor: pointer;
  }
  .hits button:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .nothing {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
</style>
