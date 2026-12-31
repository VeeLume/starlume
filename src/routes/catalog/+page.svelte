<script lang="ts">
  // Items: everything you can get, by kind, with the easiest way to get it
  // (design pass 6, Firefly note "Items design pass"). The left column narrows
  // the list to a kind, and to a place that sells it or has it as loot; both
  // hold together. An armour with its pieces and colours is one row. The picked
  // item stands beside the list with all its ways.
  //
  // Reference data, so the page is the app's own; what you hold, which
  // blueprints you own and your plans are laid over it while their modules are
  // on. Links from outside: `?sel=` names an item by its GUID, `?q=` a search.
  import { onMount, untrack, type Snippet } from "svelte";
  import { X } from "lucide-svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Placeholder, Surface, createBrowseState, createExpansion, createScroller, sampleRows, type GroupHeader, type Status } from "@veelume/ui";
  import BarLead from "$lib/components/BarLead.svelte";
  import BrowseBar, { type Filter } from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import PartBar from "$lib/components/browse/PartBar.svelte";
  import CatalogRail, { type Tab } from "$lib/components/catalog/CatalogRail.svelte";
  import EntryRow from "$lib/components/catalog/EntryRow.svelte";
  import ItemPane from "$lib/components/catalog/ItemPane.svelte";
  import {
    KINDS,
    SORTS,
    bestAt,
    byEase,
    countPlaces,
    entriesOf,
    groupHits,
    isAt,
    matching,
    narrow,
    partsOf,
    placeName,
    placeText,
    rowsOf,
    type Around,
    type Entry,
    type Heading,
    type Hit,
    type Member,
    type Row,
  } from "$lib/catalog/browse";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { UNKNOWN, fmtN, hasSource, plural, shelve, wordsOf } from "$lib/catalog/model";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { craftingStore, loadMarks } from "$lib/state/crafting.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemCatalog, loadItemDetail } from "$lib/state/itemCatalog.svelte";
  import { itemsStore, listenForItemsChanges, loadFinder } from "$lib/state/items.svelte";
  import { loadPlans, plansStore } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    kind: { kind: "one", default: "", narrows: false },
    part: { kind: "one", default: "" },
    from: { kind: "one", default: "" },
    place: { kind: "one", default: "" },
    held: { kind: "one", default: "" },
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: "kind", narrows: false },
  });
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const v = $derived(browse.values);
  /** Another list: what was picked in the old one goes, and the first of the
   *  new one is shown. */
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  const channel = $derived(dataStore.channel);
  const on = (id: string) => settingsStore.current?.enabled_modules.includes(id) ?? false;
  const myItems = $derived(on("items"));
  const plans = $derived(on("plans"));

  $effect(() => {
    if (channel && myItems && !itemsStore.finder) void loadFinder(channel);
  });
  onMount(() => {
    let gone = false;
    let unlisten: UnlistenFn | undefined;
    if (plans) void loadPlans();
    void (async () => {
      await Promise.all([ensureChannel(), loadMarks()]);
      if (myItems) unlisten = await listenForItemsChanges(() => dataStore.channel);
      if (gone) unlisten?.();
    })();
    return () => {
      gone = true;
      unlisten?.();
    };
  });

  // ── What is yours ─────────────────────────────────────────────────────────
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
  const heldIn = (members: Member[]) => members.reduce((n, m) => n + heldOf(m.item.guids), 0);
  const showHeld = $derived(myItems && !!itemsStore.finder);
  const inPlans = (e: Entry) => e.members.some((m) => plansStore.itemOf(m.item.guids));
  const around = $derived<Around>({
    places: itemCatalog.places,
    boxes: itemCatalog.boxes,
    owns: craftingStore.owns,
    read: blueprintsStore.fetchedAt != null,
  });

  // ── What shows ────────────────────────────────────────────────────────────
  // Each count leaves out the filter it is for, so it says what a press brings.
  const place = $derived(v.place ? (itemCatalog.places.find((p) => p.key === v.place) ?? null) : null);
  const words = $derived(wordsOf(v.q));
  const found = $derived(matching(itemCatalog.entries, words));

  type Option = { value: string; label: string; test: (e: Entry) => boolean };
  const heldOptions = $derived<Option[]>([
    ...(showHeld
      ? [
          { value: "yes", label: "You hold it", test: (e: Entry) => heldIn(e.members) > 0 },
          { value: "no", label: "You hold none", test: (e: Entry) => !heldIn(e.members) },
        ]
      : []),
    ...(plans ? [{ value: "plan", label: "Planned or bookmarked", test: inPlans }] : []),
  ]);
  const heldTest = $derived(heldOptions.find((o) => o.value === v.held)?.test);
  const yours = (hits: Hit[]) => (heldTest ? hits.filter((h) => heldTest(h.entry)) : hits);
  const gettable = (hits: Hit[]) => narrow(hits, (m) => hasSource(m, v.from) && (!place || isAt(m, place)));
  const ofPart = (hits: Hit[]) => hits.filter((h) => (!v.kind || h.entry.kind === v.kind) && (!v.part || h.entry.part === v.part));

  const everyKind = $derived(gettable(yours(found)));
  const inKind = $derived(everyKind.filter((h) => !v.kind || h.entry.kind === v.kind));
  const shown = $derived(ofPart(inKind));
  /** Whatever its source and place. */
  const anywhere = $derived(ofPart(yours(found)));

  const kinds = $derived.by(() => {
    const out = new Map([["", everyKind.length]]);
    for (const { entry } of everyKind) out.set(entry.kind, (out.get(entry.kind) ?? 0) + 1);
    return out;
  });
  const counts = $derived(countPlaces(anywhere));
  const withSource = (hits: Hit[], source: string) => hits.filter((h) => h.members.some((m) => hasSource(m, source))).length;
  const unknown = $derived(withSource(anywhere, UNKNOWN));

  const FROM = [
    { value: "shop", label: "Sold in shops" },
    { value: "craft", label: "Can be crafted" },
    { value: "market", label: "Offered by players" },
    { value: "loot", label: "Found as loot" },
    { value: "ship", label: "On mission ships" },
    { value: "reward", label: "Mission rewards" },
    { value: UNKNOWN, label: "No known source" },
  ];
  const filters = $derived.by<Filter[]>(() => {
    const got = ofPart(gettable(found));
    return [
      {
        id: "from",
        label: "Source",
        wide: true,
        value: v.from,
        options: [{ value: "", label: "Any source" }, ...FROM.map((f) => ({ ...f, detail: fmtN(withSource(anywhere, f.value)) }))],
      },
      ...(heldOptions.length
        ? [
            {
              id: "held",
              label: "Yours",
              value: heldTest ? v.held : "",
              options: [
                { value: "", label: showHeld ? "Held or not" : "Planned or not" },
                ...heldOptions.map((o) => ({ value: o.value, label: o.label, detail: fmtN(got.filter((h) => o.test(h.entry)).length) })),
              ],
            },
          ]
        : []),
    ];
  });
  function onfilter(id: string, value: string) {
    if (id === "sort") browse.set("sort", value);
    // A place is one of its source: another source leaves it.
    else show(id === "from" ? { from: value, place: "" } : { [id]: value });
  }

  // ── The list ──────────────────────────────────────────────────────────────
  const expanded = createExpansion("many");
  const sort = $derived(SORTS.some((s) => s.value === v.sort) ? v.sort : "kind");
  const heading = $derived<Heading>(sort === "kind" ? (v.kind ? "part" : "kind") : v.part ? "part" : v.kind ? "kind" : "");
  const groups = $derived(groupHits(shown, sort, heading, place));
  type Line = Row & { group: number };
  const lines = $derived(groups.flatMap((g, group) => rowsOf(g.hits, (k) => expanded.has(k)).map((r): Line => ({ ...r, group }))));
  const descriptor = $derived({
    sources: () => lines,
    derive: (list: Line[]) => list,
    groupBy: [{ key: (r: Line) => String(r.group), label: (k: string) => groups[Number(k)]?.label || "Items", compare: (a: string, b: string) => Number(a) - Number(b) }],
  });
  const status = $derived<Status>(itemCatalog.items ? "ready" : itemCatalog.error ? "error" : "loading");
  const total = $derived(itemCatalog.entries.filter((e) => (!v.kind || e.kind === v.kind) && (!v.part || e.part === v.part) && e.members.some((m) => hasSource(m, ""))).length);
  const count = $derived(status !== "ready" ? "" : shown.length === total || v.from === UNKNOWN ? plural(shown.length, "item") : `${fmtN(shown.length)} of ${fmtN(total)}`);

  /** What the list draws while its first rows are on their way. */
  const SAMPLE = sampleRows(12).flatMap(({ key, title }): Line[] => {
    const item = {
      ...{ guids: [key], name: title, itemType: "Shield", grade: 1, maker: "nnnnnnnn", stat: "S1", note: "nnnnnnnn", family: key, familyName: title, label: null },
      ...{ sources: ["craft" as const], shops: [], market: null, craft: { blueprint: "", seconds: 60 }, loot: [], ships: 0 },
    };
    return rowsOf(matching(entriesOf(shelve([item])), []), () => false).map((r) => ({ ...r, group: 0 }));
  });

  // A list of other items begins at its top. Its filters as one word: the
  // address also changes with a pick, which must leave the list where it is.
  const scroller = createScroller();
  const listed = $derived(JSON.stringify([v.kind, v.part, v.from, v.place, v.held]));
  $effect(() => {
    void listed;
    scroller.toStart({ move: "jump" });
  });

  // ── The picked item ───────────────────────────────────────────────────────
  const byGuid = $derived(new Map(itemCatalog.entries.flatMap((entry) => entry.members.flatMap((member) => member.item.guids.map((g) => [g, { entry, member }] as const)))));
  /** Of a row's items the one its words are about. */
  const lead = (r: Row): Member => (place && bestAt(r.members, place)[0]) || byEase(r.members, around.owns)[0];
  const picked = $derived(v.sel ? (byGuid.get(v.sel) ?? null) : null);
  /** The item beside the list; else in its place, once one is picked. */
  let beside = $state(true);
  const opened = $derived(picked ?? (beside && lines.length ? { entry: lines[0].entry, member: lead(lines[0]) } : null));
  const lit = (r: Row) => !!opened && r.entry === opened.entry && !r.open && (!r.sub || r.members.includes(opened.member));
  const selected = $derived(opened ? (lines.find(lit)?.key ?? null) : null);

  const openedKey = $derived(opened?.member.key ?? "");
  const detail = $derived(openedKey ? itemCatalog.detail(openedKey) : undefined);
  $effect(() => {
    const c = channel;
    if (c && openedKey && !detail) untrack(() => void loadItemDetail(c, opened!.member.item));
  });

  // ── The rail and the head ─────────────────────────────────────────────────
  let tab = $state<Tab>(browse.values.place.startsWith("loot:") ? "loot" : browse.values.place ? "shop" : "kinds");
  const priced = $derived(!!itemCatalog.prices?.fetchedAt);
  const title = $derived(v.kind || "All items");
  /** All the kind has, whatever the filters leave of them, so none moves. */
  const parts = $derived(v.kind ? partsOf(itemCatalog.entries.filter((e) => e.kind === v.kind && (v.from === UNKNOWN || e.members.some((m) => hasSource(m, ""))))) : []);
  const share = (n: number, of: number) => (of ? (n / of) * 100 : 0);
  const bars = $derived(
    parts.map((p) => {
      const list = inKind.filter((h) => h.entry.part === p);
      const sold = withSource(list, "shop");
      return priced
        ? { key: p, name: p, sub: `${fmtN(sold)} of ${fmtN(list.length)}`, fill: share(sold, list.length), tip: `${p}: ${fmtN(sold)} of ${fmtN(list.length)} are sold in shops` }
        : { key: p, name: p, sub: plural(list.length, "item"), fill: share(list.length, inKind.length) };
    }),
  );
  // Typing also offers the kinds and the places. Picking one takes the words
  // away, so the counts are without them.
  const wordless = $derived(v.q ? yours(matching(itemCatalog.entries, [])) : []);
  const offeredKinds = $derived.by(() => {
    const out = new Map<string, number>();
    for (const { entry } of gettable(wordless)) out.set(entry.kind, (out.get(entry.kind) ?? 0) + 1);
    return out;
  });
  const offeredPlaces = $derived(countPlaces(ofPart(wordless)));
  const offers = $derived([
    {
      title: "Kinds",
      rows: KINDS.map((k) => ({ key: k, label: k, n: offeredKinds.get(k) ?? 0, icon: lookOf(k).icon, pick: () => show({ q: "", kind: k, part: "" }) })),
    },
    {
      title: "Places",
      rows: itemCatalog.places.map((p) => ({
        key: p.key,
        label: placeName(p.name),
        n: offeredPlaces.get(p.index) ?? 0,
        icon: SOURCE_LOOK[p.source].icon,
        pick: () => {
          tab = p.source === "loot" ? "loot" : "shop";
          show({ q: "", from: p.source, place: p.key });
        },
      })),
    },
  ]);
</script>

{#snippet rail(close: () => void)}
  <CatalogRail
    bind:tab
    {kinds}
    places={itemCatalog.places}
    {counts}
    all={{ shop: withSource(anywhere, "shop"), loot: withSource(anywhere, "loot") }}
    kind={v.kind}
    source={v.from}
    {place}
    onkind={(kind) => {
      close();
      show({ kind, part: "" });
    }}
    onplace={(from, p) => {
      close();
      show({ from, place: p?.key ?? "" });
    }}
  />
{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <div class="title">
    {#if menu}{@render menu()}{:else}<h2>{title}</h2>{/if}
    {#if place}
      {@const { icon: Icon, hue } = SOURCE_LOOK[place.source]}
      <button type="button" class="place" aria-label="Leave {placeName(place.name)}" data-tip={placeText(place).join(", ")} onclick={() => show({ from: "", place: "" })}>
        <span style:color={hue}><Icon size={14} /></span>{placeName(place.name)}<X size={14} />
      </button>
    {/if}
    {#if status === "ready"}
      <div class="facts">
        <span><b>{fmtN(inKind.length)}</b>{inKind.length === 1 ? "item" : "items"}</span>
        {#if priced}<span><b>{fmtN(withSource(inKind, "shop"))}</b>sold in shops</span>{/if}
        {#if showHeld}<span><b>{fmtN(inKind.filter((h) => heldIn(h.entry.members)).length)}</b>you hold</span>{/if}
      </div>
    {/if}
  </div>
  {#if parts.length > 1}
    <PartBar label="Parts" parts={bars} picked={v.part} hue={SOURCE_LOOK.shop.hue} onpick={(part) => show({ part })} />
  {/if}
{/snippet}

{#snippet section(h: GroupHeader<Line>)}
  <div class="section"><b>{h.label}</b><span>{fmtN(h.rows.filter((r) => !r.sub).length)}</span></div>
{/snippet}

{#snippet none()}{/snippet}

<BarLead>
  <BrowseBar q={v.q} placeholder="Name, kind, size, grade or maker" sorts={SORTS} {offers} {filters} {count} {sort} onq={(q) => show({ q })} {onfilter} />
</BarLead>

{#if plans && plansStore.error}<p class="error">{plansStore.error}</p>{/if}

<BrowseColumns bind:beside {rail} railLabel="Kinds and places" heading={title} listLabel="Items" {head} picked={!!picked} onback={() => browse.set("sel", "")}>
  {#snippet list()}
    {#if status === "ready" && !shown.length && unknown && v.from !== UNKNOWN}
      <button type="button" class="link" onclick={() => show({ from: UNKNOWN, place: "" })}>Show {fmtN(unknown)} with no known source</button>
    {/if}
    <Surface.Root {descriptor} {browse} {selected} class="min-h-0 flex-1">
      <Surface.List {status} sample={SAMPLE} scroll={scroller} header={none} group={section}>
        {#snippet row(r: Line)}
          <EntryRow
            row={r}
            selected={r.key === selected}
            {heading}
            {place}
            {around}
            held={showHeld ? heldIn(r.sub ? r.members : r.entry.members) : 0}
            {plans}
            onpick={() => browse.set("sel", lead(r).key)}
            ontoggle={() => expanded.toggle(r.key)}
          />
        {/snippet}
      </Surface.List>
    </Surface.Root>
  {/snippet}
  {#snippet pane()}
    {#if opened}
      <ItemPane entry={opened.entry} member={opened.member} {detail} {place} {around} {heldOf} onpick={(key) => browse.set("sel", key)} onback={beside ? undefined : () => browse.set("sel", "")} />
    {:else}
      <div>{#if lines.length}<Placeholder>Pick an item to see how to get it.</Placeholder>{/if}</div>
    {/if}
  {/snippet}
</BrowseColumns>

<style>
  .error {
    margin: 0;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 32px;
  }
  h2 {
    margin: 0;
    white-space: nowrap;
  }
  .place {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 8px 0 10px;
    border-radius: var(--radius);
    background: var(--accent);
    font-size: 0.8125rem;
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
  }
  .place:hover {
    background: var(--secondary-hover, var(--secondary));
  }
  .place:focus-visible,
  .link:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .place span {
    display: grid;
  }
  /* One line: what has no room beside a picked place wraps out of sight, so
     picking one moves nothing. */
  .facts {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    gap: 0 16px;
    height: 22px;
    overflow: hidden;
    font-size: 0.75rem;
    line-height: 22px;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .facts b {
    margin-right: 5px;
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .section {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 14px 0 6px;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  .section b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .section span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .link {
    all: unset;
    align-self: flex-start;
    margin: 14px 10px 0;
    color: var(--primary-text);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
