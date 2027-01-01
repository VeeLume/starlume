<script lang="ts">
  // A line of a section in the pane of My Items: a name with its facts under
  // it, and its value. A press goes to what it names.
  import type { Component } from "svelte";
  import OreCube from "$lib/components/OreCube.svelte";
  import type { LineView } from "./view";

  let { line }: { line: LineView } = $props();

  const Icon = $derived(line.icon as Component<{ size?: number }> | undefined);
  const facts = $derived((line.facts ?? []).filter(Boolean));
</script>

{#snippet inside()}
  {#if line.ore}<span class="mark"><OreCube hue={line.ore.hue} gem={line.ore.gem} size={line.ore.gem ? 11 : 16} /></span>{:else if Icon}<span class="mark"><Icon size={15} /></span>{/if}
  <span class="what">
    <span class="name" data-tip={line.name}>{line.name}</span>
    {#if facts.length}<span class="facts">{#each facts as f, i (i)}<small>{f}</small>{/each}</span>{/if}
  </span>
  <b class={line.tone}>{line.value ?? ""}</b>
{/snippet}

{#if line.press}
  <button type="button" class="line" class:bare={!line.ore && !Icon} class:one={!facts.length} class:quiet={line.quiet} style:--mark={line.hue} onclick={line.press}>{@render inside()}</button>
{:else}
  <div class="line" class:bare={!line.ore && !Icon} class:one={!facts.length} class:quiet={line.quiet} style:--mark={line.hue}>{@render inside()}</div>
{/if}

<style>
  .line {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 0 11px;
    align-items: center;
    width: calc(100% + 16px);
    min-height: 42px;
    margin-inline: -8px;
    padding-inline: 8px;
    border-radius: 6px;
  }
  .one {
    min-height: 30px;
  }
  .bare {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  button {
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--hue) 14%, transparent);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .mark {
    display: grid;
    place-items: center;
    color: color-mix(in oklab, var(--mark, var(--hue)) 80%, var(--foreground));
  }
  .what {
    min-width: 0;
  }
  .name {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .facts {
    display: flex;
    gap: 12px;
    overflow: hidden;
  }
  small {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .warn {
    color: var(--warning-text);
  }
  .quiet .name {
    font-weight: 400;
    color: var(--text-dim);
  }
  .quiet .mark {
    opacity: 0.45;
  }
</style>
