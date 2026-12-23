<script lang="ts" module>
  export interface Line {
    main: string;
    under?: string;
    value?: string;
    unit?: string;
    /** What the value counts over, below it. */
    valueUnder?: string;
    /** Opens what the line names, in place of plain text. */
    href?: string;
    /** A page about it, as a link at the line's end instead of a value. */
    go?: { label: string; href: string };
    /** What the line sums up: the line opens on it. */
    inside?: Line[];
  }
</script>

<script lang="ts">
  // One block of an opened item or ship: a heading, its first lines and the
  // rest on demand. The caller remounts it per item, so "all" never carries
  // over to the next one.
  import { ArrowUpRight } from "lucide-svelte";
  import Chevron from "$lib/components/Chevron.svelte";
  import type { Look } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";

  let {
    title,
    look,
    caption = "",
    lines,
    first = 3,
    best = false,
  }: {
    title: string;
    look?: Look;
    caption?: string;
    lines: Line[];
    /** How many show before "Show all". */
    first?: number;
    /** The first line is the best one: its value stands out. */
    best?: boolean;
  } = $props();

  let all = $state(false);
  /** The lines that are open, by position. */
  let open = $state<Record<number, boolean>>({});
  const Icon = $derived(look?.icon);
</script>

{#snippet figure(l: Line)}
  <span class="value">{l.value}{#if l.unit}<small>{l.unit}</small>{/if}{#if l.valueUnder}<small class="below">{l.valueUnder}</small>{/if}</span>
{/snippet}

<section>
  <h3 style:--hue={look?.hue}>{#if Icon}<Icon size={15} />{/if}{title}<span class="caption">{caption}</span></h3>
  {#each all ? lines : lines.slice(0, first) as l, i (i)}
    {#if l.inside?.length}
      <button type="button" class="line" class:best={best && i === 0} aria-expanded={!!open[i]} onclick={() => (open[i] = !open[i])}>
        <span class="main">
          <span class="name"><span title={l.main}>{l.main}</span><Chevron open={!!open[i]} /></span>
          {#if l.under}<small>{l.under}</small>{/if}
        </span>
        {@render figure(l)}
      </button>
      {#if open[i]}
        <div class="inside">
          {#each l.inside as s, n (n)}
            <div class="spot">
              <span>{s.main}{#if s.under}<small>{s.under}</small>{/if}</span>
              {@render figure(s)}
            </div>
          {/each}
        </div>
      {/if}
    {:else}
      <div class="line" class:best={best && i === 0}>
        <span class="main">
          {#if l.href}<a href={l.href} title={l.main}>{l.main}</a>{:else}<span title={l.main}>{l.main}</span>{/if}
          {#if l.under}<small>{l.under}</small>{/if}
        </span>
        {#if l.go}
          <a class="go" href={l.go.href}>{l.go.label}<ArrowUpRight size={14} /></a>
        {:else if l.value}
          {@render figure(l)}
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
  button.line {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    width: 100%;
    padding: 4px 0;
    font-size: 0.84rem;
    cursor: pointer;
  }
  .main > .name {
    display: flex;
    align-items: center;
    gap: 5px;
    color: inherit;
  }
  .name > span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name :global(.chev) {
    color: var(--text-dim);
  }
  button.line:hover .name {
    color: var(--accent);
  }
  .inside {
    margin: 2px 0 8px;
    padding: 4px 10px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg-sunk) 55%, transparent);
  }
  .spot {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    align-items: baseline;
    padding: 5px 0;
    font-size: 0.8rem;
    color: var(--text);
  }
  .spot small {
    display: block;
    font-size: 0.75rem;
    line-height: 1.45;
    color: var(--text-dim);
  }
  .line + .line,
  .inside + .line {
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
    color: var(--accent);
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
  .value .below {
    display: block;
    margin-left: 0;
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
    color: var(--accent);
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
    color: var(--accent);
    cursor: pointer;
  }
  .main a:focus-visible,
  button.line:focus-visible,
  .go:focus-visible,
  .more:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
