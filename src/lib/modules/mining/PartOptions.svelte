<script lang="ts" module>
  import type { Snippet } from "svelte";
  import type { TipPart } from "./hovercard.svelte";
  import type { Figures } from "./swaps";

  /** One part one could put there. */
  export interface PartRow {
    /** Null: the slot left empty. */
    id: string | null;
    name: string;
    what: string;
    tip: TipPart | null;
    /** Undefined while it is measured; null when that failed. */
    to: Figures | null | undefined;
  }
</script>

<script lang="ts">
  // Every part for one place of the ship, measured, best first. A pick is a
  // try-out and the list stays open, so one can go on trying. A figure is green
  // where the part does better than the one that is fitted, and quiet
  // elsewhere; red is only for what it costs. What a part does is in its hover
  // card.
  import { X } from "lucide-svelte";
  import { Button } from "@veelume/ui";
  import { createPartTip } from "./hovercard.svelte";
  import PartTip from "./PartTip.svelte";

  let {
    title,
    instead,
    rows,
    now,
    picked,
    words,
    fewer,
    figure,
    extra = undefined,
    onpick,
    onclose = undefined,
  }: {
    title: string;
    /** What is fitted there; "" on a head that is new. */
    instead: string;
    rows: PartRow[];
    /** What the ship comes to with the fitted part; null: nothing to compare with. */
    now: Figures | null;
    picked: string | null;
    words: { main: string; second: string };
    /** Less of the second figure is better. */
    fewer: boolean;
    figure: Snippet<[PartRow]>;
    extra?: Snippet;
    onpick: (id: string | null) => void;
    /** Left out where the list always stands. */
    onclose?: () => void;
  } = $props();

  /** A loss of the second figure up to this is no reason to look twice. */
  const SMALL = 2;

  const tip = createPartTip();
  const order = $derived(
    [...rows].sort((a, b) =>
      a.to && b.to ? b.to.main - a.to.main || (b.to.second - a.to.second) * (fewer ? -1 : 1) : Number(!!b.to) - Number(!!a.to),
    ),
  );
  const done = $derived(rows.filter((r) => r.to !== undefined).length);
  const costs = (to: Figures) => now !== null && (fewer ? to.second - now.second : now.second - to.second) > SMALL;

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented || !onclose) return;
    if ((e.target as HTMLElement | null)?.closest("input, [role=listbox], [role=menu]")) return;
    onclose();
  }
</script>

<svelte:window {onkeydown} />

<section aria-label={title}>
  <header>
    <h3>{title}</h3>
    {#if instead}<small>instead of {instead}</small>{/if}
    <span class="grow"></span>
    {#if done < rows.length}<small role="status">{done} of {rows.length} measured</small>{/if}
    {#if onclose}<Button variant="ghost" size="icon" title="Close" onclick={onclose}><X size={16} /></Button>{/if}
  </header>
  {@render extra?.()}
  <div class="rows">
    {#each order as r (r.id)}
      <button type="button" class:on={r.id === picked} aria-pressed={r.id === picked} {@attach tip.for(r.tip)} onclick={() => onpick(r.id)}>
        <span class="n"><b>{r.name}</b><small>{r.what}</small></span>
        <span class="fig">{@render figure(r)}</span>
        <span class="r" class:costs={r.to && costs(r.to)}><b>{r.to ? `${r.to.second}%` : ""}</b><small>{words.second}</small></span>
        <span class="v" class:up={now && r.to && r.to.main > now.main} class:less={now && r.to && r.to.main < now.main}
          ><b>{r.to ? `${r.to.main}%` : r.to === null ? "None" : ""}</b><small>{words.main}</small></span
        >
      </button>
    {/each}
  </div>
  <PartTip {tip} />
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: none;
    min-height: 36px;
    padding: 0 6px 8px 14px;
  }
  h3 {
    margin: 0;
    font-size: 1.125rem;
    font-weight: var(--weight-semibold);
  }
  .grow {
    flex: 1;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .rows {
    flex: 1;
    min-height: 0;
    padding-bottom: 20px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr) 84px 72px;
    gap: 0 20px;
    align-items: center;
    width: 100%;
    height: 62px;
    padding: 0 16px 0 14px;
    border-radius: 10px;
    line-height: 1.35;
    cursor: pointer;
  }
  button:hover {
    background: var(--secondary);
  }
  button.on {
    background: var(--accent);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .n {
    min-width: 0;
  }
  b,
  button small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    min-height: 1.35em;
    font-weight: var(--weight-semibold);
  }
  .r,
  .v {
    text-align: right;
  }
  .r b {
    color: var(--text-dim);
  }
  .r.costs b {
    color: var(--destructive-text);
  }
  .v b {
    font-size: 1.25rem;
  }
  .v.up b {
    color: var(--success-text);
  }
  .v.less b {
    color: var(--text-dim);
  }
  @media (max-width: 1100px) {
    button {
      grid-template-columns: 130px minmax(0, 1fr) 72px 64px;
      gap: 0 12px;
    }
  }
</style>
