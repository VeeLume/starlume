<script lang="ts">
  // At the foot of a map: how long a length is, and what its marks mean.
  import type { Snippet } from "svelte";

  let { left, length, width, children }: { left: number; length: string; /** px. */ width: number; children: Snippet } = $props();
</script>

<div class="foot" style="left: {left}px">
  <div class="bar"><span>{length}</span><i style="width: {Math.round(width)}px"></i></div>
  <div class="key">{@render children()}</div>
</div>

<style>
  .foot {
    position: absolute;
    bottom: 12px;
    z-index: 7;
    display: flex;
    align-items: flex-end;
    gap: 14px;
    padding: 5px 9px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg-sunk) 72%, transparent);
    font-size: 0.75rem;
    color: var(--text-dim);
    pointer-events: none;
  }
  /* As wide as the longest bar: the key beside it never moves. */
  .bar {
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 152px;
    font-family: var(--font-mono);
    font-size: 0.72rem;
  }
  .bar i {
    display: block;
    height: 5px;
    box-sizing: border-box;
    border: 1px solid var(--text-faint);
    border-top: 0;
  }
  .key {
    display: flex;
    gap: 14px;
  }
  .key > :global(span) {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .key :global(svg) {
    width: 20px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }
</style>
