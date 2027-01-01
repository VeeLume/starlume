<script lang="ts">
  // What a catalog's list is of, above it: its icon and its name large in its
  // hue, and a few figures under it.
  import type { Component, Snippet } from "svelte";

  let {
    icon,
    hue,
    title,
    beside = undefined,
    figures = [],
    actions = undefined,
  }: {
    icon: unknown;
    hue: string;
    /** A name, or the menu that picks it in a narrower window. */
    title: string | Snippet;
    /** What else narrows the list, beside the name. */
    beside?: Snippet;
    figures?: { value: string; label: string; tip?: string }[];
    actions?: Snippet;
  } = $props();

  const Icon = $derived(icon as Component<{ size?: number; strokeWidth?: number }>);
</script>

<header style:--hue={hue}>
  <span class="tile"><Icon size={29} strokeWidth={1.6} /></span>
  <div class="what">
    <div class="name">{#if typeof title === "string"}<h2>{title}</h2>{:else}{@render title()}{/if}{@render beside?.()}</div>
    <p>{#each figures as f (f.label)}<span data-tip={f.tip}><b>{f.value}</b>{f.label}</span>{/each}</p>
  </div>
  {@render actions?.()}
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 58px;
    padding: 0 10px;
  }
  .tile {
    display: grid;
    flex: none;
    place-items: center;
    width: 58px;
    height: 58px;
    border-radius: 13px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 14px;
  }
  h2 {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 700 2rem / 1.1 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
  }
  /* The menu that picks it, where the left column has no place. */
  .what :global(.menu) {
    display: flex;
  }
  .what :global(.menu > button) {
    min-height: 35px;
    font: 700 1.625rem / 1.1 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
  }
  p {
    display: flex;
    flex-wrap: wrap;
    gap: 0 24px;
    min-height: 22px;
    margin: 2px 0 0;
    font-size: 0.875rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  b {
    margin-right: 7px;
    font-size: 1rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  @container head (max-width: 479px) {
    .tile {
      display: none;
    }
  }
</style>
