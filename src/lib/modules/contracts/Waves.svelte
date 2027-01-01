<script lang="ts">
  // The ships against you, wave by wave: how many come, as bars of what they
  // are. The picked wave's ships stand under them.
  import PaneLine from "$lib/components/browse/PaneLine.svelte";
  import { rangeOf, type Wave } from "./model";

  let { waves, of }: { waves: Wave[]; /** Another mission begins at its first wave. */ of: string } = $props();

  let at = $state(0);
  $effect.pre(() => {
    void of;
    at = 0;
  });
  const wave = $derived(waves[at] ?? waves[0]);
  const tallest = $derived(Math.max(4, ...waves.map((w) => w.max)));
  const HEIGHT = 60;
</script>

{#if waves.length > 1}
  <div class="waves" role="group" aria-label="Waves">
    {#each waves as w, i (i)}
      <button type="button" class:on={w === wave} aria-pressed={w === wave} aria-label="Wave {i + 1}, {rangeOf(w)} {w.max === 1 ? "ship" : "ships"}" onclick={() => (at = i)}>
        <b>{w.max}</b>
        <span class="bar">{#each w.groups as g, j (j)}<i class="pane-shade" style:--shade={j} style:height="{Math.max(3, (g.max / tallest) * HEIGHT)}px"></i>{/each}</span>
        <small>{i + 1}</small>
      </button>
    {/each}
  </div>
{/if}
{#each wave.groups as g, i (i)}<PaneLine shade={i} name={g.name} value={rangeOf(g)} />{/each}

<style>
  .waves {
    display: flex;
    gap: 3px;
    margin: 0 -4px 6px;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 5px;
    min-width: 0;
    max-width: 60px;
    height: 112px;
    padding: 0 2px 6px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--hue) 12%, transparent);
  }
  button.on {
    background: color-mix(in oklab, var(--hue) 22%, transparent);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .bar {
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: 82%;
    max-width: 30px;
    border-radius: 3px;
    overflow: hidden;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
