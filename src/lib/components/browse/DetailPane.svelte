<script lang="ts" module>
  export interface PaneFigure {
    label: string;
    value: string;
    good?: boolean;
    bad?: boolean;
  }
</script>

<script lang="ts">
  // The picked thing of a page that browses a catalog, beside its list: what it
  // is with its actions, its few figures, what is picked of it, then its
  // sections (`section`, `h3` with the sum in `span`, `PaneLine`s, `.link`),
  // which scroll. On ground in the hue of what it is.
  import type { Component, Snippet } from "svelte";
  import { Button } from "@veelume/ui";
  import { ArrowLeft } from "lucide-svelte";

  let {
    label,
    title,
    sub,
    icon,
    mark = undefined,
    picture = undefined,
    hue,
    actions,
    lead = undefined,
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
    /** In place of the icon's tile: what it looks like. */
    mark?: Snippet;
    /** What it looks like, over its name across the pane; it scrolls with the
     *  rest, and there is no tile. */
    picture?: Snippet;
    hue: string;
    actions?: Snippet;
    /** What matters most, before the figures. */
    lead?: Snippet;
    /** What is picked of it, under the figures: a piece, a colour, how many. */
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

  const Icon = $derived(icon as Component<{ size?: number; strokeWidth?: number }>);
  let box = $state<HTMLElement>();
  $effect(() => {
    void of;
    if (box) box.scrollTop = 0;
  });
</script>

{#snippet head()}
  <header class:plain={!!picture}>
    {#if !picture}
      {#if mark}<span class="mark">{@render mark()}</span>{:else}<span class="tile"><Icon size={23} strokeWidth={1.7} /></span>{/if}
    {/if}
    <div>
      <h2>{#if typeof title === "string"}{title}{:else}{@render title()}{/if}</h2>
      <p>{#if typeof sub === "string"}{sub}{:else}{@render sub()}{/if}</p>
    </div>
    {@render actions?.()}
  </header>
{/snippet}

<article class="pane" aria-label={label} style:--hue={hue}>
  {#if back}
    <div class="back"><Button variant="ghost" onclick={back.press}><ArrowLeft size={15} />{back.label}</Button></div>
  {/if}
  {#if !picture}{@render head()}{/if}
  <div class="scroll" bind:this={box}>
    {#if picture}
      <div class="picture">{@render picture()}</div>
      {@render head()}
    {/if}
    {@render lead?.()}
    {#if figures.length}
      <dl class="figures" class:few={figures.length < 4}>
        {#each figures as f (f.label)}<div><dd class:good={f.good} class:bad={f.bad}>{f.value}</dd><dt>{f.label}</dt></div>{/each}
      </dl>
    {/if}
    {@render top?.()}
    {#if note}<p class="reason">{note}</p>{/if}
    {@render children()}
  </div>
</article>

<style>
  h2 {
    margin: 0;
    font: 700 1.625rem / 1.12 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
    text-wrap: balance;
    overflow-wrap: anywhere;
  }
  header p {
    margin: 5px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .pane {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    container-type: inline-size;
    border-radius: 12px 12px 0 0;
    background: color-mix(in oklab, var(--hue) 9%, var(--background));
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .back {
    padding: 8px 8px 0;
  }
  header {
    display: grid;
    grid-template-columns: 46px minmax(0, 1fr) auto;
    gap: 14px;
    padding: 18px 22px 14px;
  }
  .plain {
    grid-template-columns: minmax(0, 1fr) auto;
    padding: 16px 0 14px;
  }
  .picture {
    aspect-ratio: 21 / 10;
    margin-top: 18px;
    border-radius: 10px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 11px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .mark {
    display: grid;
    place-items: center;
    height: 46px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
    padding: 0 22px 28px;
  }
  .reason {
    margin: 14px 0 0;
    padding: 9px 12px;
    border-radius: var(--radius);
    font-weight: 500;
    background: color-mix(in oklab, var(--warning) 15%, var(--background));
    color: var(--warning-text);
  }
  .figures {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 10px 12px;
    margin: 4px 0 0;
  }
  .few {
    justify-content: flex-start;
    column-gap: 30px;
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  dd {
    margin: 0;
    font-size: 1.4375rem;
    line-height: 1.2;
    letter-spacing: -0.01em;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  @container (max-width: 420px) {
    dd {
      font-size: 1.25rem;
    }
  }
  /* A section is its name and its sum over lines built the same (`PaneLine`). */
  .pane :global(section) {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid color-mix(in oklab, var(--hue) 20%, transparent);
  }
  .pane :global(h3) {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 12px;
    margin: 0 0 8px;
  }
  .pane :global(h3 span) {
    color: var(--text-strong);
  }
  /* The parts of a whole, the first the strongest: in a bar and its lines. */
  .pane :global(.pane-shade) {
    display: block;
    background: color-mix(in oklab, var(--hue) max(30%, 88% - var(--shade) * 20%), var(--sunk));
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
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
