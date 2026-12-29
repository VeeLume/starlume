<script lang="ts">
  // The panel over a map: the way up on top, what one is at, and lists below
  // that. What the star map, a place from outside and a floor plan share.
  import type { Snippet } from "svelte";
  import type { Figure } from "$lib/maps/star/panel";

  let {
    title,
    sub,
    crumbs,
    figures = [],
    scroll = $bindable(),
    onscroll,
    beside,
    top,
    foot,
    children,
  }: {
    title: string;
    sub: string;
    /** Up from here, the farthest first. */
    crumbs: { name: string; go: () => void }[];
    figures?: Figure[];
    /** The part that scrolls. */
    scroll?: HTMLDivElement;
    onscroll?: () => void;
    /** At the other end of the way up. */
    beside?: Snippet;
    /** Between the head and the lists; stays while they scroll. */
    top?: Snippet;
    foot?: Snippet;
    children: Snippet;
  } = $props();
</script>

<aside class="pane" data-panel aria-label={title}>
  {#if crumbs.length}
    <nav class="trail" aria-label="Up from here">
      <span class="crumbs">
        {#each crumbs as c (c.name)}
          <button type="button" onclick={c.go}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 18-6-6 6-6" /></svg>{c.name}</button>
        {/each}
      </span>
      {@render beside?.()}
    </nav>
  {/if}
  <header class:alone={!figures.length}>
    <h2>{title}</h2>
    <p>{sub}</p>
  </header>
  {#if figures.length}
    <div class="figs">
      {#each figures as f (f.label)}<div><b>{f.value}</b><span>{f.label}</span></div>{/each}
    </div>
  {/if}
  {@render top?.()}
  <div class="scroll" bind:this={scroll} {onscroll}>{@render children()}</div>
  {@render foot?.()}
</aside>

<style>
  .pane {
    position: absolute;
    top: 12px;
    right: 12px;
    bottom: 12px;
    z-index: 8;
    display: flex;
    flex-direction: column;
    width: 320px;
    box-sizing: border-box;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    cursor: auto;
  }
  .trail {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  .crumbs {
    display: flex;
    min-width: 0;
  }
  .trail :global(button) {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 8px 0 4px;
    border-radius: var(--radius-chip);
    font-size: 0.84rem;
    white-space: nowrap;
    color: var(--text-dim);
    cursor: pointer;
  }
  .trail :global(button:hover) {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
  }
  .trail :global(button:focus-visible) {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .trail :global(svg) {
    flex: none;
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  header {
    padding: 14px 16px 12px;
  }
  header.alone {
    border-bottom: 1px solid var(--border);
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.25rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  header p {
    margin: 3px 0 0;
    font-size: 0.8rem;
    color: var(--text-dim);
  }
  .figs {
    display: flex;
    gap: 22px;
    padding: 0 16px 14px;
    border-bottom: 1px solid var(--border);
  }
  .figs div {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .figs b {
    font-size: 1.05rem;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    color: var(--text-strong);
  }
  .figs span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-anchor: none;
  }
  .pane > :global(section),
  .scroll :global(section) {
    padding: 12px 8px 8px;
    border-bottom: 1px solid var(--border-soft);
  }
  .scroll :global(section:last-child) {
    border-bottom: 0;
  }
  .pane > :global(section h3),
  .scroll :global(h3) {
    display: flex;
    justify-content: space-between;
    margin: 0 8px 4px;
    font-family: var(--font-body);
    font-size: 0.8rem;
    font-weight: var(--weight-semibold);
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-strong);
  }
  .scroll :global(h3 span) {
    font-weight: normal;
    color: var(--text-dim);
  }
</style>
