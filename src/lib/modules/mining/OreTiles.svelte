<script lang="ts" module>
  export interface OreTile {
    id: string;
    name: string;
    /** Percent of its rocks one cracks; null: not measured, or none there. */
    v: number | null;
    /** Points it changed by. */
    diff: number;
  }
</script>

<script lang="ts">
  // Every ore with how much of its rocks one cracks. A tile measures the page
  // on that ore, or on all of them again.
  import { miningUi } from "$lib/state/mining.svelte";
  import { signed } from "./format";
  import OreCube from "$lib/components/OreCube.svelte";
  import { oreHue } from "$lib/ores";

  let { tiles }: { tiles: OreTile[] } = $props();
</script>

<div class="ores">
  {#each tiles as o (o.id)}
    <button
      type="button"
      class:on={o.id === miningUi.measureOre}
      aria-pressed={o.id === miningUi.measureOre}
      style:--share="{(o.v ?? 0) * 0.42}%"
      onclick={() => (miningUi.measureOre = o.id === miningUi.measureOre ? "" : o.id)}
    >
      <OreCube hue={oreHue(o.name)} size={18} />
      <span>{o.name}</span>
      {#if o.diff}<small class:good={o.diff > 0} class:bad={o.diff < 0}>{signed(o.diff)}</small>{/if}
      <b>{o.v === null ? "" : `${o.v}%`}</b>
    </button>
  {/each}
</div>

<style>
  .ores {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(186px, 1fr));
    gap: 8px;
    padding-bottom: 20px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 46px;
    padding: 0 10px;
    border-radius: 8px;
    background: color-mix(in oklab, var(--success) var(--share), var(--card));
    cursor: pointer;
  }
  button:hover {
    box-shadow: inset 0 0 0 1px var(--ring);
  }
  button.on {
    box-shadow: inset 0 0 0 2px var(--primary);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  b,
  small {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
</style>
