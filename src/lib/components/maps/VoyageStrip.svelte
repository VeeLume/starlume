<script lang="ts">
  // Under the map: where your ship is and what is nearest to do, or how long
  // its jump takes, from the moment the course is set; and how far its quantum
  // fuel goes.
  import type { Atlas, Node } from "$lib/maps/star/atlas";
  import { gm, shortName } from "$lib/maps/star/atlas";
  import { clock, clocks } from "$lib/maps/star/flight";
  import { roleOf } from "$lib/maps/star/panel";
  import { tankOf } from "$lib/maps/star/refuel";
  import type { Voyage } from "$lib/maps/star/voyage";
  import { hueOf, offText, under, type NextStop } from "$lib/maps/star/yours";

  let {
    atlas,
    voyage,
    drive,
    next,
    loading,
    sel,
    low,
    onshow,
  }: {
    atlas: Atlas;
    voyage: Voyage | null;
    /** The name of its quantum drive, once that is known. */
    drive: string | null;
    /** The nearest places with something to do. */
    next: NextStop[];
    /** The plans are still being worked out. */
    loading: boolean;
    /** The place one looks at. */
    sel: string;
    /** The tank is low: so many stations are left in range. */
    low: number | null;
    /** Look at a place. */
    onshow: (n: Node) => void;
  } = $props();

  const jump = $derived(voyage?.jump ?? null);
  const course = $derived(voyage?.course ?? null);
  /** The way it is on, or will be. */
  const way = $derived(
    jump
      ? { from: jump.from, to: jump.to, unnamed: jump.goal ? "Stop" : "Not named", left: jump.left }
      : course && { from: voyage?.node ?? null, to: course.to, unnamed: "Not named", left: course.all },
  );
  const takes = $derived(course?.takes ? clocks(course.takes) : "–");
  const node = $derived(voyage?.node ?? null);
  const name = (n: Node | null, or: string) => (n ? shortName(n) : or);
  /** How much of the jump is flown, percent. */
  const done = $derived(jump ? Math.max(0, Math.min(1, 1 - jump.left / jump.all)) * 100 : 0);
  const fuel = $derived(voyage?.fuel ?? null);
  const range = $derived(voyage?.range ?? null);
  /** What the tank has once it is there. */
  const after = $derived.by(() => {
    if (!course) return tankOf(voyage).fuel;
    return fuel === null || !range || course.all === null ? fuel : fuel * Math.max(0, 1 - course.all / range);
  });
  const far = (d: number) => `${Math.round(d).toLocaleString("en-US")} Gm`;
</script>

<section class="strip" aria-label="Your ship">
  <div class="cell now">
    {#if jump}
      <span>{jump.goal ? `To ${shortName(jump.goal)}` : "In quantum travel"}</span>
      <b class="time" role="timer">{jump.arrival === null ? "–" : clock(jump.arrival)}</b>
    {:else if course}
      <span>{course.to ? `To ${shortName(course.to)}` : "Course set"}</span>
      <b class:time={!takes.includes("to")}>{takes}</b>
    {:else}
      <span>{node ? roleOf(atlas, node) : voyage ? `In ${voyage.system}` : "Your ship"}</span>
      {#if node}<button type="button" onclick={() => onshow(node)}>{shortName(node)}</button>{:else}<b>{voyage ? "Open space" : "Not known"}</b>{/if}
    {/if}
  </div>
  {#if !way}
    <div class="next">
      {#each next as s (s.first.id)}
        <button type="button" class:on={s.show.id === sel} style="--hue: var({hueOf(s.first)})" onclick={() => onshow(s.show)}>
          <b>{s.first.name}</b>
          <small>{under(s.first)}</small>
          <em><span>{offText(s.off)}</span>{#if s.first.value}<span>{s.first.value}</span>{/if}{#if s.more}<span>{s.more} more there</span>{/if}</em>
        </button>
      {:else}
        {#if !loading}<p>No contract or plan names a place</p>{/if}
      {/each}
    </div>
  {:else}
  <div class="way">
      <div class="line"></div>
      <div class="line done" style="right: {(100 - done).toFixed(2)}%"></div>
      <span class="left" style="left: {((done + 100) / 2).toFixed(2)}%">{way.left === null ? "–" : gm(way.left)}</span>
      <button type="button" class="stop past" style="left: 0" disabled={!way.from} onclick={() => way.from && onshow(way.from)}><i>{name(way.from, "Start")}</i></button>
      <button type="button" class="stop" style="left: 100%" disabled={!way.to} onclick={() => way.to && onshow(way.to)}><i>{name(way.to, way.unnamed)}</i></button>
      <svg class="ship" viewBox="-13 -13 26 26" style="left: {done.toFixed(2)}%" aria-hidden="true"><path d="M11 0-8 8-4 0-8-8Z" /></svg>
  </div>
  {/if}
  <div class="cell range" class:low={low !== null}>
    <span>{low === null ? (drive ? `Range with ${drive}` : "Range") : low ? `${low} ${low === 1 ? "station" : "stations"} in range` : "No station in range"}<span>{fuel === null ? "" : `${Math.round(fuel * 100)}%`}</span></span>
    <b>{range === null ? "–" : far(range)}</b>
    <div class="gauge" aria-hidden="true"><i class="now" style="width: {(fuel ?? 0) * 100}%"></i><i style="width: {(after ?? 0) * 100}%"></i></div>
  </div>
</section>

<style>
  .strip {
    flex: none;
    display: flex;
    box-sizing: border-box;
    height: 104px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
  }
  .cell {
    flex: none;
    box-sizing: border-box;
    width: 208px;
    padding: 15px 18px;
  }
  .now {
    border-right: 1px solid var(--border);
  }
  .range {
    border-left: 1px solid var(--border);
  }
  .cell > span {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.84rem;
    color: var(--text-dim);
  }
  .cell > b,
  .cell > button {
    all: unset;
    box-sizing: border-box;
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 1.3rem;
    font-weight: var(--weight-semibold);
    line-height: 1.35;
    font-variant-numeric: tabular-nums;
    color: var(--text-strong);
  }
  .cell > button {
    cursor: pointer;
  }
  .cell > button:hover {
    text-decoration: underline;
  }
  .now > .time {
    font-size: 2.1rem;
    line-height: 1.2;
  }
  .range > span {
    display: flex;
    gap: 8px;
    justify-content: space-between;
  }
  .range > b {
    font-size: 1.5rem;
    line-height: 1.2;
  }
  .low > span {
    color: var(--hue-apricot);
  }
  .gauge {
    position: relative;
    height: 7px;
    margin-top: 9px;
    overflow: hidden;
    border-radius: 4px;
    background: var(--bg-sunk);
  }
  .gauge i {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--hue-apricot);
  }
  .gauge .now {
    border: 0;
    background: color-mix(in srgb, var(--hue-apricot) 40%, var(--bg-sunk));
  }

  .next {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
    min-width: 0;
    padding: 9px;
  }
  .next p {
    grid-column: 1 / -1;
    margin: auto;
    font-size: 0.86rem;
    color: var(--text-dim);
  }
  .next button {
    all: unset;
    position: relative;
    box-sizing: border-box;
    min-width: 0;
    padding: 9px 13px 9px 17px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .next button:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .next button.on {
    background: color-mix(in srgb, var(--text) 7%, transparent);
  }
  .next button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .next button::before {
    content: "";
    position: absolute;
    inset: 13px auto 13px 6px;
    width: 3px;
    border-radius: 2px;
    background: var(--hue);
  }
  .next b,
  .next small,
  .next em {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .next b {
    font-size: 0.95rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .next small {
    margin-top: 1px;
    font-size: 0.84rem;
    color: var(--text-dim);
  }
  .next em {
    margin-top: 5px;
    font-size: 0.88rem;
    font-style: normal;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }
  .next em > span + span {
    margin-left: 14px;
    color: var(--text-dim);
  }

  .way {
    position: relative;
    flex: 1;
    min-width: 0;
    margin: 0 72px;
  }
  .way > * {
    position: absolute;
  }
  .line {
    top: 49px;
    left: 0;
    right: 0;
    height: 3px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 42%, var(--bg-raised));
  }
  .line.done {
    background: color-mix(in srgb, var(--text) 32%, var(--bg-raised));
  }
  .left {
    top: 22px;
    transform: translateX(-50%);
    font-size: 0.86rem;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text);
  }
  .stop {
    all: unset;
    position: absolute;
    box-sizing: border-box;
    top: 42px;
    width: 17px;
    height: 17px;
    margin-left: -8.5px;
    border: 3px solid var(--accent);
    border-radius: 999px;
    background: var(--bg-raised);
  }
  .stop:enabled {
    cursor: pointer;
  }
  .stop.past {
    top: 45px;
    width: 11px;
    height: 11px;
    margin-left: -5.5px;
    border: 0;
    background: color-mix(in srgb, var(--text) 45%, var(--bg-raised));
  }
  .stop i {
    position: absolute;
    left: 50%;
    top: calc(100% + 7px);
    max-width: 132px;
    overflow: hidden;
    text-overflow: ellipsis;
    transform: translateX(-50%);
    font-style: normal;
    font-size: 0.84rem;
    white-space: nowrap;
    color: var(--text);
  }
  .stop.past i {
    top: calc(100% + 10px);
    color: var(--text-dim);
  }
  .stop:enabled:hover i {
    text-decoration: underline;
  }
  .stop:focus-visible,
  .cell > button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .ship {
    top: 50.5px;
    width: 26px;
    height: 26px;
    margin: -13px 0 0 -13px;
    pointer-events: none;
  }
  .ship path {
    fill: var(--text-strong);
    stroke: var(--bg-raised);
    stroke-width: 3;
    stroke-linejoin: round;
    paint-order: stroke;
  }
</style>
