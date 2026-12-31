<script lang="ts" module>
  export interface PaneFigure {
    label: string;
    value: string;
    good?: boolean;
  }
</script>

<script lang="ts">
  // The picked thing of a page that browses a catalog, beside its list: what it
  // is with its actions, what stands in the way, its few figures, then its
  // sections (`section`, `h3` with notes in `span`, `.link`), which scroll. The
  // one raised thing on the page.
  import type { Component, Snippet } from "svelte";
  import { Button } from "@veelume/ui";
  import { ArrowLeft } from "lucide-svelte";

  let {
    label,
    title,
    sub,
    icon,
    hue,
    actions,
    top = undefined,
    note = "",
    figures,
    of,
    back = undefined,
    children,
  }: {
    label: string;
    title: string | Snippet;
    sub: string | Snippet;
    icon: unknown;
    hue: string;
    actions?: Snippet;
    /** Controls that stay while the rest scrolls. */
    top?: Snippet;
    note?: string;
    /** None: the pane shows its own. */
    figures: PaneFigure[];
    /** Its key: another one begins at its top. */
    of: string;
    /** Back to the list, where the pane stands in its place. */
    back?: { label: string; press: () => void };
    children: Snippet;
  } = $props();

  const Icon = $derived(icon as Component<{ size?: number }>);
  let box = $state<HTMLElement>();
  $effect(() => {
    void of;
    if (box) box.scrollTop = 0;
  });
</script>

<article class="pane" aria-label={label}>
  {#if back}
    <div class="back"><Button variant="ghost" onclick={back.press}><ArrowLeft size={15} />{back.label}</Button></div>
  {/if}
  <header>
    <span class="tile" style:--hue={hue}><Icon size={15} /></span>
    <div>
      <h2>{#if typeof title === "string"}{title}{:else}{@render title()}{/if}</h2>
      <p>{#if typeof sub === "string"}{sub}{:else}{@render sub()}{/if}</p>
    </div>
    {@render actions?.()}
  </header>
  {@render top?.()}
  <div class="scroll" bind:this={box}>
    {#if note}<p class="reason">{note}</p>{/if}
    {#if figures.length}
      <dl class="figures">
        {#each figures as f (f.label)}<div><dt>{f.label}</dt><dd class:good={f.good}>{f.value}</dd></div>{/each}
      </dl>
    {/if}
    {@render children()}
  </div>
</article>

<style>
  h2 {
    margin: 0;
  }
  header p {
    margin: 2px 0 0;
    color: var(--text-dim);
  }
  .pane {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    container-type: inline-size;
    border: 1px solid var(--border);
    border-bottom: 0;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
    background: var(--card);
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .back {
    padding: 8px 8px 0;
  }
  header {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) auto;
    gap: 12px;
    padding: 16px 18px 14px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 18px 28px;
  }
  .reason {
    margin: 0 0 14px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    color: var(--warning-text);
  }
  .figures {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 1px;
    margin: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--border);
  }
  .figures > div {
    min-width: 0;
    padding: 8px 12px;
    background: var(--card);
  }
  @container (max-width: 479px) {
    .figures {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  dd {
    margin: 0;
    font-size: 1.125rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .pane :global(section) {
    padding-top: 16px;
  }
  .pane :global(h3) {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 12px;
    margin: 0 0 8px;
  }
  .pane :global(h3 span) {
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .pane :global(.link) {
    all: unset;
    color: var(--primary-text);
    cursor: pointer;
  }
  .pane :global(.link:hover) {
    text-decoration: underline;
  }
  .pane :global(.link:focus-visible) {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
