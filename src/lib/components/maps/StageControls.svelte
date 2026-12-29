<script lang="ts">
  // The buttons every map has: all of it, closer, farther. A map's own ones
  // come in between.
  import type { Snippet } from "svelte";

  let {
    right,
    whole,
    onwhole,
    onzoom,
    children,
  }: {
    right: number;
    /** What the first button does, in words. */
    whole: string;
    onwhole: () => void;
    onzoom: (by: number) => void;
    children?: Snippet;
  } = $props();
</script>

<div class="ctl" data-panel style="right: {right}px">
  <button type="button" data-tip={whole} aria-label={whole} onclick={onwhole}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 3H5a2 2 0 0 0-2 2v3M21 8V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3M16 21h3a2 2 0 0 0 2-2v-3" /></svg>
  </button>
  {@render children?.()}
  <button type="button" aria-label="Zoom out" onclick={() => onzoom(1 / 1.5)}>−</button>
  <button type="button" aria-label="Zoom in" onclick={() => onzoom(1.5)}>+</button>
</div>

<style>
  .ctl {
    position: absolute;
    bottom: 12px;
    z-index: 7;
    display: flex;
    gap: 6px;
    cursor: auto;
  }
  .ctl :global(button) {
    all: unset;
    box-sizing: border-box;
    display: grid;
    place-items: center;
    min-width: 32px;
    height: 32px;
    padding: 0 9px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-raised);
    color: var(--text-dim);
    font-size: 0.8rem;
    cursor: pointer;
  }
  .ctl :global(button:hover) {
    border-color: color-mix(in srgb, var(--text) 25%, var(--border));
    color: var(--text);
  }
  .ctl :global(button[aria-pressed="true"]) {
    border-color: var(--accent-border);
    background: var(--accent-fill);
    color: var(--text-strong);
  }
  .ctl :global(button:focus-visible) {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
