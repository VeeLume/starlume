<script lang="ts">
  // The kinds of work in the list, with how many missions each has: a press
  // shows only that one, another one all of them again. As many as the width
  // holds; the Work menu has every one.
  import { lookOf } from "./look";

  let {
    works,
    picked,
    onpick,
  }: {
    /** The order they stand in, which a filter leaves as it is. */
    works: { work: string; n: number }[];
    picked: string;
    onpick: (work: string) => void;
  } = $props();

  let width = $state(900);
  const shown = $derived.by(() => {
    const first = works.slice(0, Math.max(2, Math.min(8, Math.floor((width - 20) / 110))));
    const on = works.find((w) => w.work === picked);
    return !on || first.includes(on) ? first : [...first.slice(0, -1), on];
  });
</script>

<div class="works" role="group" aria-label="Kind of work" bind:clientWidth={width}>
  {#each shown as w (w.work)}
    {@const { icon: Icon, hue } = lookOf(w.work)}
    <button type="button" class:on={w.work === picked} aria-pressed={w.work === picked} style:--hue={hue} onclick={() => onpick(w.work === picked ? "" : w.work)}>
      <Icon size={18} />
      <span><b>{w.n.toLocaleString("en-US")}</b><small>{w.work}</small></span>
    </button>
  {/each}
</div>

<style>
  .works {
    display: flex;
    gap: 5px;
    /* Its height also while there is nothing to show yet. */
    min-height: 46px;
    padding: 12px 10px 0;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex: 1 1 auto;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 180px;
    height: 46px;
    padding: 0 9px;
    border-radius: var(--radius);
    background: color-mix(in oklab, var(--hue) 9%, var(--background));
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  button.on {
    background: color-mix(in oklab, var(--hue) 28%, var(--background));
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  button > :global(svg) {
    flex: none;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  span {
    min-width: 0;
    line-height: 1.2;
  }
  b,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-size: 0.9375rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
