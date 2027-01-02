<script lang="ts" module>
  export interface Filter {
    id: string;
    label: string;
    value: string;
    options: { value: string; label: string; detail?: string }[];
    /** Its choices need more room than most. */
    wide?: boolean;
  }
</script>

<script lang="ts">
  // The one row of a page that browses a catalog (Contracts, Crafting, Items): the
  // search field, the filters that narrow the list, how many are left, and the
  // order. Typing also offers what the menus have no room for; a pick stands in
  // the field as a word.
  import type { Snippet } from "svelte";
  import { Select } from "@veelume/ui";
  import WordField, { type FieldGroup, type FieldRow, type FieldWord } from "$lib/components/WordField.svelte";

  let {
    q,
    placeholder,
    words = [],
    offers,
    before = undefined,
    filters,
    count,
    sort,
    sorts,
    onq,
    onfilter,
  }: {
    q: string;
    placeholder: string;
    words?: FieldWord[];
    /** What typing can find beside the rows; the most frequent first. */
    offers: { title: string; rows: FieldRow[] }[];
    /** What the page is seen with, before its filters (a ship). */
    before?: Snippet;
    filters: Filter[];
    count: string;
    sort: string;
    sorts: { value: string; label: string }[];
    onq: (q: string) => void;
    onfilter: (id: string, value: string) => void;
  } = $props();

  const suggestions = $derived.by<FieldGroup[]>(() => {
    const typed = q.trim().toLowerCase();
    if (typed.length < 2) return [];
    return offers.map((g) => ({ title: g.title, rows: g.rows.filter((r) => r.label.toLowerCase().includes(typed)).slice(0, 4) }));
  });
</script>

<div class="bar">
  <div class="find">
    <WordField {words} {q} placeholder={words.length ? "" : placeholder} {suggestions} {onq} onback={() => words.at(-1)?.remove?.()} />
  </div>
  <div class="menus">
    {@render before?.()}
    {#each filters as f (f.id)}
      <Select class="menu{f.wide ? ' wide' : ''}{f.value ? ' set' : ''}" label={f.label} options={f.options} value={f.value} onchange={(v) => onfilter(f.id, v)} />
    {/each}
    <span class="count">{count}</span>
    <Select class="sort" label="Sort" options={sorts} value={sort} onchange={(v) => onfilter("sort", v)} />
  </div>
</div>

<style>
  .bar {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .find {
    flex: 999 1 260px;
    display: flex;
    min-width: 0;
  }
  .menus {
    flex: 1 0 auto;
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
  }
  .menus > :global(.menu) {
    width: 142px;
    flex: 0 1 auto;
  }
  .menus > :global(.wide),
  .menus > :global(.sort) {
    width: 186px;
    flex: 0 1 auto;
  }
  /* Only the menu's own button: open, it has a second one, unseen and as large
   * as the window, that closes it. */
  .menus > :global(.set > button[aria-haspopup]) {
    background: var(--accent);
    color: var(--foreground);
  }
  .count {
    flex: 0 1 auto;
    width: 104px;
    min-width: max-content;
    margin-left: auto;
    text-align: right;
    font-size: 0.75rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* A small window has the order beside the search, and the menus under it. */
  @media (max-width: 900px) {
    .find {
      flex-basis: calc(100% - 194px);
    }
    .menus {
      display: contents;
    }
    .menus > :global(.sort) {
      order: 1;
    }
    .menus > :global(.menu) {
      order: 2;
    }
    .count {
      order: 3;
      width: auto;
    }
  }
</style>
