<script lang="ts">
  // One thing to pick in the left column (`BrowseRail`) of a page that browses
  // a catalog: its icon in its hue, its name and how many of the list it has.
  import type { Component } from "svelte";

  let {
    icon,
    hue,
    name,
    detail = "",
    n = undefined,
    on,
    onclick,
  }: {
    icon: unknown;
    hue: string;
    name: string;
    /** Beside the name: a size. */
    detail?: string;
    /** None for a choice that counts nothing. */
    n?: number;
    on: boolean;
    onclick: () => void;
  } = $props();

  const Icon = $derived(icon as Component<{ size?: number }>);
</script>

<button type="button" class:on class:nil={n === 0} aria-pressed={on} style:--hue={hue} {onclick}>
  <span class="icon"><Icon size={16} /></span>
  <span class="what"><span class="name" data-tip={name}>{name}</span>{#if detail}<small>{detail}</small>{/if}</span>
  {#if n !== undefined}<small>{n.toLocaleString("en-US")}</small>{/if}
</button>

<style>
  button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
    width: 100%;
    height: 36px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  button:hover {
    background: var(--secondary);
  }
  button.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .nil {
    opacity: 0.45;
  }
  .icon {
    display: grid;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .what {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
  .name {
    min-width: 0;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .on .name {
    font-weight: var(--weight-semibold);
  }
  small {
    flex: none;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
