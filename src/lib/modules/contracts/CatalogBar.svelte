<script lang="ts" module>
  export interface Filter {
    id: string;
    label: string;
    value: string;
    options: { value: string; label: string; detail?: string }[];
  }
</script>

<script lang="ts">
  // The page's one row: the search field, the four filters that narrow the
  // list, how many are left, and the order. Typing also offers what the menus
  // have no room for (a faction, a place, a blueprint, a rule); a pick stands
  // in the field as a word.
  import { Select } from "@veelume/ui";
  import WordField, { type FieldGroup, type FieldRow, type FieldWord } from "$lib/components/WordField.svelte";
  import { SORTS } from "./model";

  let {
    q,
    words,
    offers,
    filters,
    count,
    sort,
    onq,
    onfilter,
  }: {
    q: string;
    words: FieldWord[];
    /** What typing can find beside missions; the most frequent first. */
    offers: { title: string; rows: FieldRow[] }[];
    filters: Filter[];
    count: string;
    sort: string;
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
    <WordField {words} {q} placeholder={words.length ? "" : "Mission, place or blueprint"} {suggestions} {onq} onback={() => words.at(-1)?.remove?.()} />
  </div>
  <div class="menus">
    {#each filters as f (f.id)}
      <Select class="menu{f.value ? ' set' : ''}" label={f.label} options={f.options} value={f.value} onchange={(v) => onfilter(f.id, v)} />
    {/each}
    <span class="count">{count}</span>
    <Select class="sort" label="Sort" options={SORTS} value={sort} onchange={(v) => onfilter("sort", v)} />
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
  .menus > :global(.sort) {
    width: 186px;
    flex: 0 1 auto;
  }
  .menus > :global(.set > button) {
    background: var(--accent);
    color: var(--foreground);
  }
  .count {
    flex: 0 1 104px;
    min-width: max-content;
    margin-left: auto;
    text-align: right;
    font-size: 0.75rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
