<script lang="ts">
  // Each laser on the rock and what it does through the plan: one follows the
  // bar, the others stay at a throttle and cut the beam with everyone. Picking
  // a line shows the bar and the waves for whoever works it; the lead can go
  // to another one.
  import type { MiningCatalogView, OperatorView } from "$lib/bindings";
  import { laserShort } from "./format";

  let {
    catalog,
    operators,
    names,
    places,
    picked,
    onpick,
    onlead,
  }: {
    catalog: MiningCatalogView;
    operators: OperatorView[];
    names: string[];
    places: string[];
    /** The one shown; -1: everyone. */
    picked: number;
    onpick: (index: number) => void;
    onlead: (index: number) => void;
  } = $props();

  const laser = (o: OperatorView) => laserShort(catalog.lasers.find((l) => l.id === o.laser)?.name ?? "Unknown laser");
</script>

<section>
  <h3>
    Each laser
    {#if picked >= 0 && !operators[picked]?.lead}
      <button type="button" class="link" data-tip="It follows the bar, the others stay at a throttle" onclick={() => onlead(operators[picked].index)}>Let {names[picked]} lead</button>
    {:else}
      <span>Pick one to see its own plan</span>
    {/if}
  </h3>
  {#each operators as o, k (o.index)}
    <button type="button" class="op" class:on={k === picked} aria-pressed={k === picked} onclick={() => onpick(k === picked ? -1 : k)}>
      <b>{names[k]}</b>
      <small>{laser(o)}{#if places[k]}<span>{places[k]}</span>{/if}</small>
      <span class="v" class:lead={o.lead}>{o.lead ? "Follows the bar" : `Stays at ${Math.round((o.hold ?? 1) * 100)}%`}</span>
    </button>
  {/each}
</section>

<style>
  section {
    padding-top: 16px;
    font-variant-numeric: tabular-nums;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 10px;
    margin: 0 0 4px;
  }
  h3 > span,
  small {
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  small span {
    margin-left: 10px;
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
    border-radius: var(--radius);
  }
  .op {
    display: flex;
    align-items: baseline;
    gap: 10px;
    width: calc(100% + 16px);
    padding: 5px 8px;
    margin-inline: -8px;
    border-radius: var(--radius);
  }
  .op:hover {
    background: var(--secondary);
  }
  .op.on {
    background: var(--accent);
  }
  .link {
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--primary-text);
  }
  .link:hover {
    text-decoration: underline;
  }
  b {
    font-weight: 500;
    white-space: nowrap;
  }
  small {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .v {
    margin-left: auto;
    white-space: nowrap;
  }
  .lead {
    color: var(--success-text);
  }
</style>
