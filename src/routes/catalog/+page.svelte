<script lang="ts">
  // Items: every item you can get and where it comes from (UX board "Item
  // Catalog", 2026-12-22). One field scopes the list by group and shelf,
  // then searches; the source filter is also the key to the icons in the
  // rows. Colourways fold into one row that opens them below itself; an item
  // opens beside the list and closes with ✕ or Esc. Plan and Bookmark end every
  // item's row and the opened item's header. Reference data, so the
  // page is the app's own; what you hold and which blueprints you own are
  // laid over it while their modules are on.
  import { onMount } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Placeholder, Surface, createBrowseState, createExpansion, type GroupHeader, type Status } from "@veelume/ui";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import ItemPane from "$lib/components/catalog/ItemPane.svelte";
  import ItemRow from "$lib/components/catalog/ItemRow.svelte";
  import WordField, { type FieldGroup, type FieldRow, type FieldWord } from "$lib/components/WordField.svelte";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import {
    SCOPES,
    SOURCES,
    SOURCE_NAME,
    UNKNOWN,
    fmtN,
    found,
    hasSource,
    inScope,
    rowsOf,
    shelfOrder,
    shelvesOf,
    wordsOf,
    type CatalogRow,
    type Shelf,
  } from "$lib/catalog/model";
  import { loadMarks } from "$lib/state/crafting.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemCatalog, loadItemCatalog, loadItemDetail, refreshPrices, watchItemCatalog } from "$lib/state/itemCatalog.svelte";
  import { itemsStore, listenForItemsChanges, loadFinder } from "$lib/state/items.svelte";
  import { loadPlans, plansStore } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    in: { kind: "one", default: "", narrows: false },
    type: { kind: "one", default: "", narrows: false },
    source: { kind: "one", default: "", narrows: false },
    sel: { kind: "one", default: "", narrows: false },
  });
  const v = $derived(browse.values);
  const expanded = createExpansion("many");

  let ready = $state(false);
  let sheetOpen = $state(!!browse.values.sel);
  let sheetWidth = $state<number | null>(400);
  /** How wide the rows are: a scrollbar takes its room from them only. */
  let shelfWidth = $state(0);

  const channel = $derived(dataStore.channel);
  const myItems = $derived(settingsStore.current?.enabled_modules.includes("items") ?? false);
  const plans = $derived(settingsStore.current?.enabled_modules.includes("plans") ?? false);

  // The statuses count too: a new build under the same channel is a new list.
  $effect(() => {
    void dataStore.statuses;
    if (channel) void loadItemCatalog(channel);
  });
  $effect(() => {
    if (channel && myItems && !itemsStore.finder) void loadFinder(channel);
  });

  onMount(() => {
    const unwatch = watchItemCatalog();
    let gone = false;
    let unlisten: UnlistenFn | undefined;
    if (plans) void loadPlans();
    void (async () => {
      await Promise.all([ensureChannel(), loadMarks()]);
      ready = true;
      if (myItems) unlisten = await listenForItemsChanges(() => dataStore.channel);
      if (gone) unlisten?.();
      else void refreshPrices();
    })();
    return () => {
      gone = true;
      unwatch();
      unlisten?.();
    };
  });

  // ── What shows ────────────────────────────────────────────────────────────
  const items = $derived(itemCatalog.items ?? []);
  const words = $derived(wordsOf(v.q));
  /** Everything the field leaves, whatever its source: what the chips count. */
  const scoped = $derived(items.filter((x) => inScope(x, { scope: v.in, shelf: v.type })));
  const matching = $derived(words.length ? scoped.filter((x) => found(x, words)) : scoped);
  const shown = $derived(matching.filter((x) => hasSource(x, v.source)));

  /** What you hold, by item GUID; a replaced ship's old parts are gone. */
  const holdings = $derived.by(() => {
    const out = new Map<string, number>();
    if (!myItems) return out;
    for (const i of itemsStore.finder?.items ?? []) {
      if (i.ownership !== "bricked") out.set(i.kind.guid, (out.get(i.kind.guid) ?? 0) + i.stack);
    }
    return out;
  });
  const heldOf = (guids: string[]) => guids.reduce((n, g) => n + (holdings.get(g) ?? 0), 0);
  const showHeld = $derived(myItems && !!itemsStore.finder);

  const rows = $derived(rowsOf(shown, (k) => expanded.has(k), heldOf));
  const onShelf = $derived.by(() => {
    const out = new Map<string, number>();
    for (const x of shown) out.set(x.shelf.name, (out.get(x.shelf.name) ?? 0) + 1);
    return out;
  });

  const descriptor = $derived({
    sources: () => rows,
    derive: (list: CatalogRow[]) => list,
    groupBy: [{ key: (r: CatalogRow) => r.shelf.name, compare: (a: string, b: string) => shelfOrder(a) - shelfOrder(b) }],
  });
  const status = $derived<Status>(itemCatalog.items ? "ready" : itemCatalog.error ? "error" : "loading");

  // ── The opened item ───────────────────────────────────────────────────────
  const opened = $derived(v.sel ? (items.find((x) => x.item.guids.includes(v.sel)) ?? null) : null);
  const detail = $derived(opened ? itemCatalog.detail(opened.key) : undefined);
  $effect(() => {
    if (channel && opened && !detail) void loadItemDetail(channel, opened.item);
  });
  /** Lit: the item, or the closed family it is in. */
  const lit = (r: CatalogRow) => !!opened && (r.kind === "family" ? !r.open && r.members.some((m) => m.key === opened.key) : r.key === opened.key);

  function pick(r: CatalogRow) {
    if (r.kind === "family") {
      expanded.toggle(r.key);
      return;
    }
    browse.set("sel", r.key);
    sheetOpen = true;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !sheetOpen) return;
    if ((e.target as HTMLElement | null)?.closest("input, textarea, select, [role=menu]")) return;
    sheetOpen = false;
  }

  // ── The field ─────────────────────────────────────────────────────────────
  const setWords = (patch: { in?: string; type?: string }) => browse.setMany({ q: "", ...patch });
  const sourced = $derived(items.filter((x) => hasSource(x, v.source)));
  const count = (scope: string, shelf = "") => sourced.filter((x) => inScope(x, { scope, shelf })).length;
  const scopeRow = (s: string): FieldRow => ({
    key: s,
    label: s,
    n: count(s),
    icon: lookOf(s).icon,
    cur: s === v.in,
    pick: () => setWords({ in: s, type: "" }),
  });
  const shelfRow = (s: Shelf): FieldRow => ({
    key: s.name,
    label: s.name,
    n: count(s.scope, s.name),
    icon: lookOf(s.name).icon,
    cur: s.name === v.type,
    pick: () => setWords({ in: s.scope, type: s.name }),
  });
  const shelfRows = (scope: string) => shelvesOf(scope).map(shelfRow).filter((r) => r.n);

  const fieldWords = $derived.by<FieldWord[]>(() => {
    const out: FieldWord[] = [];
    if (v.in) out.push({ key: "in", label: v.in, menu: [{ rows: SCOPES.map(scopeRow) }], remove: () => setWords({ in: "", type: "" }) });
    if (v.type) out.push({ key: "type", label: v.type, menu: [{ rows: shelfRows(v.in) }], remove: () => setWords({ type: "" }) });
    return out;
  });
  const suggestions = $derived.by<FieldGroup[]>(() => {
    const q = v.q.trim().toLowerCase();
    if (!q) return v.type ? [] : [{ rows: v.in ? shelfRows(v.in) : SCOPES.map(scopeRow) }];
    // While typing the list itself answers; only a kind is worth offering.
    const kinds = (v.in ? [v.in] : SCOPES).flatMap(shelvesOf).filter((s) => s.name !== v.type && s.name.toLowerCase().includes(q));
    return [{ rows: kinds.map(shelfRow).filter((r) => r.n).slice(0, 5) }];
  });
  function onback() {
    if (v.type) setWords({ type: "" });
    else if (v.in) setWords({ in: "" });
  }

  // ── Header ────────────────────────────────────────────────────────────────
  const total = $derived(items.filter((x) => hasSource(x, "")).length);
  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");
  /** A source nothing in this scope has gets no chip; typing never moves one. */
  const chips = $derived(SOURCES.filter((s) => s === v.source || scoped.some((x) => hasSource(x, s))));
  const setSource = (s: string) => browse.set("source", v.source === s ? "" : s);
  const unknownHits = $derived(v.source === UNKNOWN ? 0 : matching.filter((x) => hasSource(x, UNKNOWN)).length);
</script>

<svelte:window {onkeydown} />

{#snippet columns()}
  <div class="colsrow" aria-hidden="true">
    <div class="cat-grid cols" style:width={shelfWidth ? `${shelfWidth}px` : undefined}>
      <span></span><span>Item</span><span class="stat">Kind</span><span>Sources</span><span class="right">Lowest price</span>
      {#if showHeld}<span class="held right">Held</span>{/if}<span></span>
    </div>
  </div>
{/snippet}

{#snippet section(h: GroupHeader<CatalogRow>)}
  <div class="shelf" bind:clientWidth={shelfWidth}><h2>{h.label}</h2><span>{fmtN(onShelf.get(h.label) ?? 0)}</span></div>
{/snippet}

{#snippet nothing()}
  <div class="nothing">
    <p>Nothing matches.</p>
    {#if unknownHits}
      <button type="button" class="link" onclick={() => browse.set("source", UNKNOWN)}>Show {fmtN(unknownHits)} with no known source</button>
    {/if}
  </div>
{/snippet}

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <header class="pagehead">
      <h1>Items</h1>
      {#if itemCatalog.items}<span class="n">{fmtN(total)}</span>{/if}
      <span class="grow"></span>
      {#if itemCatalog.prices && !itemCatalog.prices.fetchedAt}
        {#if itemCatalog.prices.online}
          <span class="note">{itemCatalog.prices.error ? "Shop prices could not be read" : "Reading shop prices…"}</span>
        {:else}
          <a class="note" href="/settings/online">Shop prices need online mode</a>
        {/if}
      {/if}
      {#if channel}<span class="n">{channel.toUpperCase()} {release}</span>{/if}
    </header>

    <div class="fieldrow">
      <WordField words={fieldWords} q={v.q} placeholder="Type, size, grade, maker or name" {suggestions} onq={(text) => browse.set("q", text)} {onback} />
    </div>

    <div class="sources" role="group" aria-label="Source">
      {#each chips as s (s)}
        {@const look = SOURCE_LOOK[s]}
        {@const Icon = look.icon}
        <button type="button" class="chip" class:on={v.source === s} style="--hue: {look.hue}" aria-pressed={v.source === s} onclick={() => setSource(s)}>
          <Icon size={15} />{SOURCE_NAME[s]}<span>{fmtN(matching.filter((x) => hasSource(x, s)).length)}</span>
        </button>
      {/each}
      <span class="grow"></span>
      <button type="button" class="chip" class:on={v.source === UNKNOWN} aria-pressed={v.source === UNKNOWN} onclick={() => setSource(UNKNOWN)}>
        No known source<span>{fmtN(matching.filter((x) => hasSource(x, UNKNOWN)).length)}</span>
      </button>
    </div>

    {#if itemCatalog.error}<p class="error">{itemCatalog.error}</p>{/if}
    {#if plans && plansStore.error}<p class="error">{plansStore.error}</p>{/if}

    <div class="work" class:with-held={showHeld} class:with-plans={plans}>
      <Surface.Supporting
        title="Item"
        open={sheetOpen}
        onopen={(next) => (sheetOpen = next)}
        width={sheetWidth}
        onresize={(w) => (sheetWidth = w)}
      >
        {#snippet main()}
          <div class="listbox">
            <Surface.Root {descriptor} {browse} selected={opened?.key ?? null} class="min-h-0 flex-1">
              <Surface.List {status} header={columns} group={section} empty={nothing}>
                {#snippet row(r: CatalogRow)}
                  <ItemRow row={r} selected={lit(r)} held={showHeld} {plans} onclick={() => pick(r)} />
                {/snippet}
              </Surface.List>
            </Surface.Root>
          </div>
        {/snippet}
        {#snippet pane()}
          {#if opened}
            <ItemPane shelved={opened} {detail} />
          {:else}
            <Placeholder>Pick an item to see where it comes from.</Placeholder>
          {/if}
        {/snippet}
      </Surface.Supporting>
    </div>
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    height: 100%;
    min-height: 0;
  }
  .pagehead {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.6rem;
    font-weight: var(--weight-bold);
    color: var(--text-strong);
  }
  .n {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .note {
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  a.note {
    color: var(--accent);
  }
  .grow {
    flex: 1;
  }

  .fieldrow {
    display: flex;
  }
  .sources {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .chip {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: var(--text-small);
    white-space: nowrap;
    color: var(--text);
    cursor: pointer;
  }
  .chip :global(svg) {
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
  }
  .chip span {
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .chip:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .chip:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  /* No bolder text when on: the chips beside it would move. */
  .chip.on {
    border-color: var(--accent-border);
    background: var(--accent-fill-weak);
    color: var(--text-strong);
  }

  .work {
    --end: 20px;
    flex: 1;
    min-height: 0;
  }
  .work.with-plans {
    --end: 52px;
  }
  /* The columns of the header row and of every ItemRow. */
  .work :global(.cat-grid) {
    display: grid;
    grid-template-columns: 32px minmax(130px, 1fr) minmax(0, 132px) 111px 92px var(--end);
    column-gap: 12px;
    align-items: center;
    padding: 0 10px;
  }
  .work.with-held :global(.cat-grid) {
    grid-template-columns: 32px minmax(130px, 1fr) minmax(0, 132px) 111px 92px 40px var(--end);
  }
  /* Beside an open item in a small window what you hold makes way. */
  .listbox {
    display: flex;
    flex-direction: column;
    height: 100%;
    container-type: inline-size;
  }
  @container (max-width: 639px) {
    .work.with-held :global(.cat-grid) {
      grid-template-columns: 32px minmax(130px, 1fr) minmax(0, 104px) 111px 92px var(--end);
    }
    .work :global(.cat-grid > .held) {
      display: none;
    }
  }
  .colsrow {
    flex-shrink: 0;
    border-bottom: 1px solid var(--border);
  }
  /* The list steps grouped rows in by 12px. */
  .work :global(.cat-grid.cols) {
    box-sizing: border-box;
    padding-left: 22px;
    height: 30px;
    font-family: var(--font-display);
    font-size: 0.7rem;
    letter-spacing: var(--label-tracking);
    text-transform: var(--label-transform);
    white-space: nowrap;
    color: var(--text-dim);
  }
  .right {
    text-align: right;
  }
  .shelf {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 14px 10px 6px;
    border-bottom: 1px solid var(--border);
    font-size: 0.82rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .shelf h2 {
    margin: 0;
    font-family: var(--font-body);
    font-size: inherit;
    font-weight: var(--weight-semibold);
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-strong);
  }
  .nothing {
    padding: 28px 10px;
    color: var(--text-dim);
  }
  .nothing p {
    margin: 0 0 6px;
  }
  .link {
    all: unset;
    color: var(--accent);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .link:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
