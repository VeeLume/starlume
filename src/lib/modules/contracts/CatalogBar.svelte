<script lang="ts">
  // The catalog's header band (Surface.List's `header` escape hatch), the bar
  // from the Contracts mock instead of the kit's search + filter panel:
  //
  //  - one field: typing offers factions, places, categories and blueprints;
  //    the arrow keys go through them, Enter takes one; a pick becomes a
  //    token in the field (UX board verdict: "one typed field whose picks become filters"), × or Backspace removes it;
  //  - filter chips with the count each would leave (the surface's counts:
  //    search plus every other facet);
  //  - the sort.
  //
  //  - the rank picker: the ladder's cells, a pick keeps missions open there.
  //
  // Everything stays the surface's URL-backed browse state, so back and
  // forward walk the filters. A candidate for the kit once a second catalog
  // wants it (a pattern on 2+ pages goes to the kit).
  import { Select, getSurfaceContext, pageSearch } from "@veelume/ui";
  import { Search, X } from "lucide-svelte";

  type Browse = {
    values: Record<string, string | string[]>;
    set(key: string, value: string): void;
    setMany(values: Record<string, string>): void;
  };

  let {
    browse,
    blueprints,
    rankNames,
    total,
  }: {
    browse: Browse;
    /** Blueprints any mission grants: guid and name, for the field's offers. */
    blueprints: { guid: string; name: string }[];
    /** The rank picker's ladder, lowest first (the picked faction's, else the common one). */
    rankNames: string[];
    /** Missions in the whole catalog, for the count line. */
    total: number;
  } = $props();

  const s = getSurfaceContext();

  /** Facets whose picks live as tokens in the field; the rest are chips. */
  const TOKEN_FACETS: Record<string, string> = { faction: "faction", region: "place", category: "category" };
  /** Chip groups, in order; a thin rule sits between groups. */
  const CHIP_FACETS = ["status", "system", "gives", "legal", "share", "repeat"];

  // Mirrors the URL's q (the effect below), so typing never waits on navigation.
  let draft = $state("");
  let open = $state(false);
  let input: HTMLInputElement | undefined = $state();

  const value = (id: string) => String(browse.values[id] ?? "");

  const tokens = $derived([
    ...(value("bp")
      ? [{ id: "bp", label: blueprints.find((b) => b.guid === value("bp"))?.name ?? "blueprint", kind: "grants" }]
      : []),
    ...Object.entries(TOKEN_FACETS)
      .filter(([id]) => value(id))
      .map(([id, kind]) => ({
        id,
        label: s.facets.find((f) => f.id === id)?.options.find((o) => o.value === value(id))?.label ?? value(id),
        kind,
      })),
  ]);

  interface Offer {
    key: string;
    label: string;
    kind: string;
    count: number | null;
    pick: () => void;
  }

  // What the typed word could mean, most missions first; a blueprint scopes
  // the catalog to the missions that grant it.
  const offers = $derived.by((): Offer[] => {
    const q = draft.trim().toLowerCase();
    if (q.length < 2) return [];
    const out: Offer[] = [];
    for (const [id, kind] of Object.entries(TOKEN_FACETS)) {
      const facet = s.facets.find((f) => f.id === id);
      for (const o of facet?.options ?? []) {
        if (!o.value || value(id) === o.value || !o.label.toLowerCase().includes(q)) continue;
        out.push({
          key: `${id}:${o.value}`,
          label: o.label,
          kind,
          count: s.counts[id]?.[o.value] ?? null,
          pick: () => browse.setMany({ [id]: o.value, q: "" }),
        });
      }
    }
    out.sort((a, b) => (b.count ?? 0) - (a.count ?? 0));
    const bps = blueprints
      .filter((b) => b.name.toLowerCase().includes(q) && b.guid !== value("bp"))
      .slice(0, 4)
      .map((b) => ({
        key: `bp:${b.guid}`,
        label: b.name,
        kind: "blueprint",
        count: null,
        pick: () => browse.setMany({ bp: b.guid, q: "" }),
      }));
    return [...out.slice(0, 6), ...bps];
  });

  /** Where the arrow keys or the pointer went; the first one is meant until then. */
  let chosen = $state<string | null>(null);
  const at = $derived(Math.max(0, offers.findIndex((o) => o.key === chosen)));
  const shows = $derived(open && offers.length > 0);

  function pick(o: Offer) {
    o.pick();
    draft = "";
    open = false;
    chosen = null;
    input?.focus();
  }

  function typed(text: string) {
    draft = text;
    open = true;
    chosen = null;
    browse.set("q", text);
  }

  function keydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && offers.length) {
      e.preventDefault();
      if (!open) {
        open = true;
        return;
      }
      const step = e.key === "ArrowDown" ? 1 : -1;
      chosen = offers[(at + step + offers.length) % offers.length].key;
    } else if (e.key === "Enter" && shows) {
      e.preventDefault();
      pick(offers[at]);
    } else if (e.key === "Escape") {
      open = false;
      chosen = null;
    } else if (e.key === "Backspace" && draft === "" && tokens.length) {
      browse.set(tokens[tokens.length - 1].id, "");
    }
  }

  // The URL is the truth: back/forward or a token's × can change q.
  $effect(() => {
    const q = String(browse.values.q ?? "");
    if (q !== draft && document.activeElement !== input) draft = q;
  });

  const chipGroups = $derived(
    CHIP_FACETS.map((id) => {
      const facet = s.facets.find((f) => f.id === id);
      return {
        id,
        label: facet?.label ?? id,
        chips: (facet?.options ?? [])
          .filter((o) => o.value)
          .map((o) => ({
            key: `${id}:${o.value}`,
            label: o.label,
            on: value(id) === o.value,
            count: s.counts[id]?.[o.value] ?? 0,
            toggle: () => browse.set(id, value(id) === o.value ? "" : o.value),
          })),
      };
    }).filter((g) => g.chips.length > 0),
  );

  // The rank picker: one cell per rank of the ladder; a pick keeps the
  // missions open at that rank (its window contains it).
  const rank = $derived(value("rank"));
  const rankAt = $derived(rankNames.indexOf(rank));

  const shown = $derived(s.visible.length);
  const fmt = (n: number) => n.toLocaleString("en-US");
</script>

<div class="bar">
  <div class="row1">
  <div class="field-wrap">
    <label class="field">
      <Search size={15} aria-hidden="true" />
      {#each tokens as t (t.id)}
        <span class="tok">
          {t.kind === "grants" ? `Grants ${t.label}` : t.label}<small>{t.kind === "grants" ? "blueprint" : t.kind}</small>
          <button type="button" aria-label="Remove {t.label}" onclick={() => browse.set(t.id, "")}><X size={11} /></button>
        </span>
      {/each}
      <input
        bind:this={input}
        {@attach pageSearch}
        type="text"
        value={draft}
        placeholder={tokens.length ? `Search ${shown} missions` : "Search, or type a faction, place, category or blueprint"}
        aria-label="Search the catalog"
        aria-expanded={shows}
        aria-activedescendant={shows ? `contracts-offer-${at}` : undefined}
        aria-controls="contracts-offers"
        role="combobox"
        aria-autocomplete="list"
        oninput={(e) => typed(e.currentTarget.value)}
        onkeydown={keydown}
        onfocus={() => (open = true)}
        onblur={() => setTimeout(() => (open = false), 120)}
      />
    </label>
    {#if shows}
      <ul class="offers" id="contracts-offers" role="listbox">
        {#each offers as o, i (o.key)}
          <li id="contracts-offer-{i}" role="option" aria-selected={i === at} onpointermove={() => (chosen = o.key)}>
            <button type="button" tabindex="-1" class:at={i === at} onmousedown={(e) => e.preventDefault()} onclick={() => pick(o)}>
              <span class="lbl">{o.label}</span>
              <span class="kind">{o.kind}</span>
              {#if o.count != null}<span class="n">{o.count}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  <span class="count">{shown === total ? `${fmt(total)} missions` : `${fmt(shown)} of ${fmt(total)}`}</span>
  <Select
    class="w-40 shrink-0"
    label="Sort"
    options={s.sorts.map((o) => ({ value: o.value, label: o.label }))}
    value={s.activeSort?.value ?? ""}
    onchange={(v) => browse.set("sort", v)}
  />
  </div>

  <div class="row2">
    {#if rankNames.length > 1}
      <div class="rankpick" role="group" aria-label="Open at rank">
        <span class="rp-l">Open at</span>
        <span class="rp-cells">
          {#each rankNames as name, i (name)}
            <button
              type="button"
              class:on={i === rankAt}
              aria-pressed={i === rankAt}
              aria-label="{name}, {s.counts.rank?.[name] ?? 0} missions"
              data-tip="{name}: {s.counts.rank?.[name] ?? 0} missions"
              onclick={() => browse.set("rank", i === rankAt ? "" : name)}
            ></button>
          {/each}
        </span>
        <span class="rp-v" class:set={rankAt >= 0}>{rankAt >= 0 ? rank : "any rank"}</span>
        <button type="button" class="rp-x" class:hidden={rankAt < 0} aria-label="Any rank" disabled={rankAt < 0} onclick={() => browse.set("rank", "")}><X size={12} /></button>
      </div>
    {/if}
    <div class="chips" role="group" aria-label="Filter">
      {#each chipGroups as g, gi (g.id)}
        {#if gi > 0}<span class="sep" aria-hidden="true"></span>{/if}
        {#each g.chips as c (c.key)}
          <button type="button" class="chip" class:on={c.on} aria-pressed={c.on} onclick={c.toggle}>
            {c.label}<span class="n">{fmt(c.count)}</span>
          </button>
        {/each}
      {/each}
    </div>
  </div>
</div>

<style>
  .bar {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 12px 10px;
    border-bottom: 1px solid var(--border);
  }
  .row1 {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .field-wrap {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .field {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    min-height: 38px;
    padding: 4px 10px;
    box-sizing: border-box;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    color: var(--text-faint);
  }
  .field:focus-within {
    border-color: var(--accent-border);
  }
  .field input {
    all: unset;
    flex: 1;
    min-width: 180px;
    font-size: 0.875rem;
    color: var(--text);
  }
  .field input::placeholder {
    color: var(--text-faint);
  }
  .tok {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 4px 0 9px;
    border-radius: var(--radius-chip);
    background: var(--accent-fill-weak);
    border: 1px solid var(--accent-border);
    font-size: var(--text-small);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .tok small {
    color: var(--text-faint);
    font-size: 0.7rem;
  }
  .tok button {
    all: unset;
    cursor: pointer;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 3px;
    color: var(--text-dim);
  }
  .tok button:hover {
    color: var(--text-strong);
  }
  .offers {
    position: absolute;
    z-index: 20;
    top: calc(100% + 4px);
    left: 0;
    min-width: 320px;
    max-width: 520px;
    margin: 0;
    padding: 4px;
    list-style: none;
    background: var(--bg-raised);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: var(--shadow-panel);
  }
  .offers button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 48px;
    gap: 12px;
    align-items: baseline;
    width: 100%;
    padding: 7px 10px;
    border-radius: 6px;
    font-size: 0.875rem;
    color: var(--text);
  }
  .offers button.at {
    background: var(--accent-fill-faint);
  }
  .offers .lbl {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .offers .kind {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .offers .n {
    text-align: right;
    font-size: 0.75rem;
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }
  .row2 {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 12px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .sep {
    width: 1px;
    height: 18px;
    margin: 0 4px;
    background: var(--border);
  }
  .rankpick {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding-right: 10px;
    margin-right: 2px;
    border-right: 1px solid var(--border);
    font-size: var(--text-small);
  }
  .rp-l {
    color: var(--text-faint);
  }
  .rp-cells {
    display: inline-flex;
    gap: 2px;
  }
  .rp-cells button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    width: 18px;
    height: 24px;
    border-radius: 3px;
    background: var(--bg-sunk);
    border: 1px solid var(--border);
  }
  .rp-cells button:hover {
    border-color: var(--accent-border);
  }
  .rp-cells button.on {
    background: color-mix(in srgb, var(--primary) 55%, transparent);
    border-color: var(--primary);
  }
  .rp-cells button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  /* Fixed width (the longest common rank name), no weight change, and the
   * clear button's slot always reserved: picking a rank moves nothing. */
  .rp-v {
    width: 132px;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .rp-v.set {
    color: var(--text-strong);
  }
  .rp-x {
    all: unset;
    cursor: pointer;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 3px;
    color: var(--text-dim);
  }
  .rp-x:hover {
    color: var(--text-strong);
  }
  .rp-x.hidden {
    visibility: hidden;
  }
  .chip {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    font-size: var(--text-small);
    line-height: 1;
    padding: 6px 10px;
    border-radius: var(--radius-chip);
    border: 1px solid var(--border);
    color: var(--text-dim);
    white-space: nowrap;
  }
  .chip:hover {
    color: var(--text);
  }
  .chip:focus-visible {
    outline: 2px solid var(--ring);
    outline-offset: 1px;
  }
  /* No weight change on the active chip: bold is wider, and a chip must
   * not move under the pointer that just clicked it. */
  .chip.on {
    background: var(--accent-fill-weak);
    border-color: var(--accent-border);
    color: var(--text-strong);
  }
  /* The count keeps one width whatever it reads (up to "1,706"), so the
   * chips stay put as the numbers change. */
  .chip .n {
    display: inline-block;
    min-width: 5ch;
    text-align: right;
    font-size: 0.7rem;
    color: var(--text-faint);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }
  .count {
    flex: none;
    min-width: 13ch;
    text-align: right;
    font-size: var(--text-small);
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }
</style>
