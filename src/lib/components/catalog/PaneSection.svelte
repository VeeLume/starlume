<script lang="ts" module>
  export interface Line {
    main: string;
    under?: string;
    value?: string;
    unit?: string;
    /** Opens what the line names, in place of plain text. */
    href?: string;
    /** A page about it, as a link at the line's end instead of a value. */
    go?: { label: string; href: string };
  }
</script>

<script lang="ts">
  // One block of an opened item or ship: a heading, its first lines and the
  // rest on demand. The caller remounts it per item, so "all" never carries
  // over to the next one.
  import { ArrowUpRight } from "lucide-svelte";
  import type { Snippet } from "svelte";
  import type { Look } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";

  let {
    title,
    look,
    caption = "",
    lines,
    first = 3,
    best = false,
    row,
  }: {
    title: string;
    look?: Look;
    caption?: string;
    lines: Line[];
    /** How many show before "Show all". */
    first?: number;
    /** The first line is the best one: its value stands out. */
    best?: boolean;
    /** Draws a line, by its position, in place of the plain one. */
    row?: Snippet<[number]>;
  } = $props();

  let all = $state(false);
  const Icon = $derived(look?.icon);
</script>

<section>
  <h3 style:--hue={look?.hue}>{#if Icon}<Icon size={15} />{/if}{title}<span class="caption">{caption}</span></h3>
  {#each all ? lines : lines.slice(0, first) as l, i (i)}
    {#if row}
      {@render row(i)}
    {:else}
      <div class="line" class:best={best && i === 0}>
        <span class="main">
          {#if l.href}<a href={l.href} data-tip={l.main}>{l.main}</a>{:else}<span data-tip={l.main}>{l.main}</span>{/if}
          {#if l.under}<small>{l.under}</small>{/if}
        </span>
        {#if l.go}
          <a class="go" href={l.go.href}>{l.go.label}<ArrowUpRight size={14} /></a>
        {:else if l.value}
          <span class="value">{l.value}{#if l.unit}<small>{l.unit}</small>{/if}</span>
        {/if}
      </div>
    {/if}
  {/each}
  {#if lines.length > first}
    <button type="button" class="more" onclick={() => (all = !all)}>{all ? "Show fewer" : `Show all ${fmtN(lines.length)}`}</button>
  {/if}
</section>

<style>
  section {
    padding: 12px 0 10px;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
  }
  section:last-child {
    border-bottom: 0;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 0 6px;
    font-family: var(--font-body);
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-strong);
  }
  h3 :global(svg) {
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
  }
  .caption {
    margin-left: auto;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    padding: 4px 0;
    font-size: 0.84rem;
  }
  .line + .line {
    border-top: 1px solid color-mix(in srgb, var(--border) 45%, transparent);
  }
  .main {
    min-width: 0;
    color: var(--text);
  }
  .main > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .main a {
    color: inherit;
    text-decoration: none;
  }
  .main a:hover {
    color: var(--primary-text);
    text-decoration: underline;
  }
  .line small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .value {
    text-align: right;
    white-space: nowrap;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .value small {
    margin-left: 5px;
    font-weight: 400;
  }
  .best .value {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .go {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 500;
    color: var(--primary-text);
    text-decoration: none;
  }
  .go:hover,
  .more:hover {
    text-decoration: underline;
  }
  .more {
    all: unset;
    padding: 6px 0 2px;
    font-size: 0.78rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .main a:focus-visible,
  .go:focus-visible,
  .more:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
