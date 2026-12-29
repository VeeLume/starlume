<script lang="ts">
  // Over the map: where your ship flies to and how to get there, and how
  // sure its place on the map is.
  import { clock, closeBy, far, turn } from "$lib/maps/star/flight";
  import type { Here, Way } from "$lib/bindings";

  let {
    here,
    way,
    missed,
    target,
    on,
    lacks,
    onshow,
    onstop,
  }: {
    here: Here | null;
    way: Way | null;
    missed: number | null;
    /** What the target is called. */
    target: string | null;
    /** The planet or moon the ship is at. */
    on: string | null;
    /** What the position waits for. */
    lacks: "settings" | "game" | null;
    /** Look at the ship, or the target while there is none. */
    onshow: () => void;
    onstop: () => void;
  } = $props();

  const near = $derived(closeBy(way, here?.sure ?? null));
  const figures = $derived([
    ...(way && near ? [["Distance", "Close by"]] : []),
    ...(way && !near ? [["Distance", far(way.distance)], ["Turn", way.turn === null ? "" : turn(way.turn)], ["Arrival", way.arrival === null ? "" : clock(way.arrival)]] : []), // prettier-ignore
    ...(here ? [["Off by up to", far(here.sure)]] : []),
    ...(here && missed !== null ? [["Was off by", far(missed)]] : []),
  ]);
</script>

<div class="card" data-panel role="group" aria-label="Your flight">
  <header>
    <button type="button" class="name" onclick={onshow}>{#if target}<small>Fly to</small>{target}{:else}<small>Your ship</small>{on ?? "Not known"}{/if}</button>
    {#if target}<button type="button" class="stop" aria-label="Stop flying there" data-tip="Stop flying there" onclick={onstop}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg></button>{/if}
  </header>
  {#if figures.length}
    <dl>
      {#each figures as [name, value] (name)}<div><dt>{name}</dt><dd>{value || "–"}</dd></div>{/each}
    </dl>
  {/if}
  {#if !here}
    <p>
      {#if lacks === "settings"}Your ship shows here once telemetry is on. <a href="/settings">Open Settings</a>
      {:else if lacks === "game"}Your ship shows here while the game runs.
      {:else}Your ship shows here once you jump to an outpost or fly into one. You can also right-click the ground where it is.{/if}
    </p>
  {:else if target && !way}
    <p>Your ship is on another planet or moon.</p>
  {/if}
</div>

<style>
  .card {
    position: absolute;
    bottom: 52px;
    left: 12px;
    z-index: 7;
    box-sizing: border-box;
    width: 292px;
    padding: 9px 12px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    cursor: auto;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .name {
    all: unset;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.95rem;
    color: var(--text-strong);
    cursor: pointer;
  }
  .name:hover {
    text-decoration: underline;
  }
  .name:focus-visible,
  .stop:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  small {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .stop {
    all: unset;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: var(--radius);
    color: var(--text-dim);
    cursor: pointer;
  }
  .stop:hover {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text);
  }
  svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px 10px;
    margin: 8px 0 0;
  }
  dt {
    font-size: 0.72rem;
    color: var(--text-dim);
  }
  dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
    font-size: 0.95rem;
    white-space: nowrap;
    color: var(--text);
  }
  p {
    margin: 8px 0 0;
    font-size: 0.8rem;
    line-height: 1.4;
    color: var(--text-dim);
  }
</style>
