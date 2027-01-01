<script lang="ts">
  // A line of a section in the pane (`DetailPane`): a mark, a name and its
  // value. Every section is made of these, so the pane reads in one way.
  import type { Component } from "svelte";

  let {
    icon = undefined,
    hue = undefined,
    shade = undefined,
    name,
    value = "",
    tone = "",
    quiet = false,
    on = undefined,
    onclick = undefined,
  }: {
    icon?: unknown;
    /** The icon's colour, where it says something. */
    hue?: string;
    /** In place of an icon: the part of a bar above it, 0 the first. */
    shade?: number;
    name: string;
    value?: string;
    tone?: "good" | "";
    /** Done or yours already. */
    quiet?: boolean;
    /** One of several to pick from, and whether it is the picked one. */
    on?: boolean;
    onclick?: () => void;
  } = $props();

  const Icon = $derived(icon as Component<{ size?: number }> | undefined);
</script>

{#snippet inside()}
  <span class="mark" style:color={hue && !quiet ? `color-mix(in oklab, ${hue} 80%, var(--foreground))` : undefined}>
    {#if shade != null}<i class="pane-shade" style:--shade={shade}></i>{:else if Icon}<Icon size={15} />{/if}
  </span>
  <span class="name" data-tip={name}>{name}</span>
  <b class={tone}>{value}</b>
{/snippet}

{#if onclick}
  <button type="button" class="line" class:quiet class:on class:pick={on != null} aria-pressed={on} {onclick}>{@render inside()}</button>
{:else}
  <div class="line" class:quiet>{@render inside()}</div>
{/if}

<style>
  .line {
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 0 10px;
    align-items: center;
    width: 100%;
    min-height: 28px;
    color: color-mix(in oklab, var(--foreground) 82%, var(--background));
  }
  button.line {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 0 10px;
    align-items: center;
    width: calc(100% + 16px);
    min-height: 28px;
    margin-inline: -8px;
    padding-inline: 8px;
    border-radius: 6px;
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--hue) 14%, transparent);
  }
  button.on {
    background: color-mix(in oklab, var(--hue) 24%, transparent);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .mark {
    display: grid;
    place-items: center;
    color: var(--text-dim);
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .good {
    color: var(--success-text);
  }
  .quiet,
  .quiet b {
    font-weight: 400;
    color: var(--text-dim);
  }
  .quiet .good {
    color: var(--success-text);
  }
</style>
