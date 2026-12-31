<script lang="ts">
  // Crafting: every blueprint by kind (design pass 1 A, Firefly note 'Crafting
  // design direction'), laid out as Contracts is. The kinds stand on the left
  // with how much of each is yours, the picked one's items in the middle, each
  // saying what stands between you and it, and its recipe on the right.
  //
  // Links from outside: `?sel=` names an item, or a piece of an armour set
  // (Plans, Items, Ctrl+K), and `?q=` a search.
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Placeholder, Surface, createBrowseState, createScroller, sampleRows, type Status } from "@veelume/ui";
  import type { BlueprintRowView, ManufacturerRowView, MissionEntryView } from "$lib/bindings";
  import BrowseBar, { type Filter } from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import PartBar from "$lib/components/browse/PartBar.svelte";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import type { You } from "$lib/missions";
  import { loadOwnedBlueprints } from "$lib/state/blueprints.svelte";
  import { getBlueprints, getManufacturers, getMissions } from "$lib/state/catalog.svelte";
  import { craftingStore, listenForStockChanges, loadMarks, loadStock } from "$lib/state/crafting.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { loadPlans, plansStore } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { loadStanding, standingStore } from "$lib/state/standing.svelte";
  import { CLASSES, KINDS, SORTS, groupItems, itemsOf, partsOf, place, sortItems, waysOf, type PlacedItem } from "./browse";
  import ItemLine from "./ItemLine.svelte";
  import KindRail from "./KindRail.svelte";
  import { lookOf } from "./look";
  import RecipePane from "./RecipePane.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    kind: { kind: "one", default: "", narrows: false },
    part: { kind: "one", default: "" },
    show: { kind: "one", default: "" },
    material: { kind: "one", default: "" },
    class: { kind: "one", default: "" },
    from: { kind: "one", default: "" },
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: "near", narrows: false },
  });
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const v = $derived(browse.values);
  /** Another list: what was picked in the old one goes, and the first of the
   *  new one is shown. */
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  // ── The blueprints, and what they are to you ──────────────────────────────
  let blueprints = $state.raw<BlueprintRowView[]>([]);
  let makers = $state.raw<ManufacturerRowView[]>([]);
  let missions = $state.raw<MissionEntryView[] | null>(null);
  let ready = $state(false);
  let loading = $state(true);
  let error = $state("");
  const channel = $derived(dataStore.channel);

  async function load(c: string) {
    const [rows, names, all] = await Promise.all([getBlueprints(c), getManufacturers(c), getMissions(c), loadStock(c)]);
    if (c !== channel) return;
    loading = false;
    error = typeof rows === "string" ? rows : "";
    if (typeof rows !== "string") blueprints = rows;
    if (typeof names !== "string") makers = names;
    missions = typeof all === "string" ? null : all;
  }
  // A channel appears during a cook, and changes with the picker.
  $effect(() => {
    const c = channel;
    if (c && ready) untrack(() => void load(c));
  });

  let unlisten: UnlistenFn | undefined;
  onMount(() => {
    void (async () => {
      unlisten = await listenForStockChanges(() => dataStore.channel);
      // Plans marks the rows planned or bookmarked: one small file read.
      const plans = settingsStore.current?.enabled_modules.includes("plans") && plansStore.plans === null ? loadPlans() : null;
      await Promise.all([ensureChannel(), loadOwnedBlueprints(), loadMarks(), loadStanding(), plans]);
      ready = true;
    })();
  });
  onDestroy(() => unlisten?.());

  const you = $derived<You | null>(
    standingStore.known ? { rows: standingStore.rows, completed: standingStore.completed, tags: standingStore.tags } : null,
  );
  const ways = $derived(missions && waysOf(missions, you, craftingStore.owns));
  const catalog = $derived(itemsOf(blueprints, new Map(makers.flatMap((m) => (m.name ? [[m.name, m.code] as const] : [])))));
  const items = $derived(
    catalog.map((i) => place(i, { owns: craftingStore.owns, stock: craftingStore.stockRead ? craftingStore.stock : null, ways, markOf: plansStore.markOf })),
  );

  // ── What shows ────────────────────────────────────────────────────────────
  const inKind = $derived(items.filter((i) => !v.kind || i.kind === v.kind));
  const parts = $derived(v.kind ? partsOf(inKind) : []);
  const own = $derived(inKind.filter((i) => !v.part || i.part === v.part));
  const words = $derived(v.q.toLowerCase().split(/\s+/).filter(Boolean));
  /** The search knows an item by its missions too. */
  const missionText = $derived(
    new Map(catalog.map((i) => [i.key, i.families.flatMap((f) => f.variants.flatMap((x) => (ways?.get(x.guid) ?? []).map((w) => w.title))).join("\n").toLowerCase()])),
  );
  const searched = $derived(own.filter((i) => words.every((w) => i.text.includes(w) || missionText.get(i.key)!.includes(w))));

  type Option = { value: string; label: string; test: (i: PlacedItem) => boolean };
  const materials = $derived([...new Set(items.flatMap((i) => [...i.materials]))].sort((a, b) => a.localeCompare(b)));
  const menus = $derived<{ id: "show" | "material" | "class" | "from"; label: string; all: string; options: Option[] }[]>([
    {
      id: "show",
      label: "Blueprint",
      all: "Any blueprint",
      options: [
        { value: "yours", label: "Yours", test: (i) => i.owned > 0 },
        { value: "get", label: "Not yours yet", test: (i) => !i.owned },
        ...(craftingStore.stockRead ? [{ value: "ready", label: "Ready to craft", test: (i: PlacedItem) => i.stage === "ready" }] : []),
        { value: "planned", label: "Planned", test: (i) => i.mark === "planned" },
        { value: "bookmarked", label: "Bookmarked", test: (i) => i.mark === "bookmarked" },
      ],
    },
    {
      id: "material",
      label: "Material",
      all: "Any material",
      options: materials.map((m) => ({ value: m, label: m, test: (i) => i.materials.has(m) })),
    },
    { id: "class", label: "Class", all: "Any class", options: CLASSES.map((c) => ({ value: c, label: c, test: (i) => i.class === c })) },
    {
      id: "from",
      label: "Comes from",
      all: "Any source",
      options: [
        ...(you
          ? [
              { value: "open", label: "Missions you can take", test: (i: PlacedItem) => i.ways.some((w) => w.standing === "open") },
              { value: "later", label: "Missions not open yet", test: (i: PlacedItem) => i.ways.some((w) => w.standing !== "open") },
            ]
          : [{ value: "mission", label: "Missions", test: (i: PlacedItem) => i.ways.length > 0 }]),
        { value: "none", label: "No mission", test: (i) => i.stage === "none" },
      ],
    },
  ]);
  const passes = (i: PlacedItem, but = "") => menus.every((f) => f.id === but || (f.options.find((o) => o.value === v[f.id])?.test(i) ?? true));
  const fmt = (n: number) => n.toLocaleString("en-US");
  const filters = $derived<Filter[]>(
    menus.map((f) => {
      // What each choice would leave, with the other menus as they are.
      const left = searched.filter((i) => passes(i, f.id));
      return {
        id: f.id,
        label: f.label,
        value: f.options.some((o) => o.value === v[f.id]) ? v[f.id] : "",
        options: [{ value: "", label: f.all }, ...f.options.map((o) => ({ value: o.value, label: o.label, detail: fmt(left.filter(o.test).length) }))],
      };
    }),
  );

  const sort = $derived(SORTS.some((s) => s.value === v.sort) ? v.sort : "near");
  const byPart = $derived(parts.length > 1 && !v.part);
  const groups = $derived(groupItems(sortItems(searched.filter((i) => passes(i)), sort), byPart ? "part" : sort === "near" ? "stage" : ""));
  const shown = $derived(groups.flatMap((g) => g.rows));
  const groupOf = $derived(new Map(groups.flatMap((g, i) => g.rows.map((r) => [r.key, i] as const))));
  const descriptor = $derived({
    sources: () => shown,
    derive: (list: PlacedItem[]) => list,
    groupBy: [
      {
        key: (i: PlacedItem) => String(groupOf.get(i.key) ?? 0),
        label: (k: string) => groups[Number(k)]?.label ?? "",
        compare: (a: string, b: string) => Number(a) - Number(b),
      },
    ],
  });
  const status = $derived<Status>(error ? "error" : !ready || (loading && !!channel) ? "loading" : "ready");
  const count = $derived(
    status !== "ready" ? "" : shown.length === own.length ? `${fmt(own.length)} ${own.length === 1 ? "item" : "items"}` : `${fmt(shown.length)} of ${fmt(own.length)}`,
  );

  /** What the list draws while its first rows are on their way. */
  const SAMPLE = sampleRows(12).flatMap(({ key, title }) => {
    const row: BlueprintRowView = {
      ...{ guid: key, name: title, family: key, familyName: title, variant: null, category: null, itemType: "WeaponPersonal", subType: "" },
      ...{ size: 1, grade: 1, class: null, manufacturer: "nnnnnnnn", craftSeconds: 60, materials: [{ name: "nnnnnnnn", scu: 1, count: null, minQuality: 0 }] },
    };
    return itemsOf([row]).map((i) => place(i, { owns: () => true, stock: new Map(), ways: null, markOf: () => null }));
  });

  // A list of other items begins at its top.
  const scroller = createScroller();
  // Its filters as one word: the address also changes with a pick, which must
  // leave the list where it is.
  const listed = $derived(JSON.stringify([v.kind, v.part, v.show, v.material, v.class, v.from]));
  $effect(() => {
    void listed;
    scroller.toStart({ move: "jump" });
  });

  // ── The picked item ───────────────────────────────────────────────────────
  const picked = $derived(v.sel ? (shown.find((i) => i.key === v.sel || i.families.some((f) => f.key === v.sel)) ?? null) : null);
  /** The recipe beside the list; else in its place, once one is picked. */
  let beside = $state(true);
  const item = $derived(picked ?? (beside ? (shown[0] ?? null) : null));

  const heading = $derived(v.kind || "All kinds");
  const tally = $derived({
    yours: inKind.filter((i) => i.owned > 0).length,
    ready: craftingStore.stockRead ? inKind.filter((i) => i.stage === "ready").length : null,
    open: you ? inKind.filter((i) => i.stage === "open").length : null,
  });

  // Typing also offers the kinds and materials.
  const offers = $derived([
    {
      title: "Kinds",
      rows: KINDS.map((k) => ({
        key: k,
        label: k,
        n: items.filter((i) => i.kind === k).length,
        icon: lookOf(k).icon,
        pick: () => show({ q: "", kind: k, part: "" }),
      })),
    },
    {
      title: "Materials",
      rows: materials.map((m) => ({ key: m, label: m, n: own.filter((i) => i.materials.has(m)).length, pick: () => show({ q: "", material: m }) })),
    },
  ]);
</script>

{#snippet bar()}
  <BrowseBar
    q={v.q}
    placeholder="Item, material or mission"
    sorts={SORTS}
    {offers}
    {filters}
    {count}
    {sort}
    onq={(q) => browse.set("q", q)}
    onfilter={(id, value) => (id === "sort" ? browse.set("sort", value) : show({ [id]: value }))}
  />
{/snippet}

{#snippet rail(close: () => void)}
  <KindRail
    {items}
    picked={v.kind}
    onpick={(kind) => {
      close();
      show({ kind, part: "" });
    }}
  />
{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <div class="title">
    {#if menu}{@render menu()}{:else}<h2>{heading}</h2>{/if}
    {#if status === "ready"}
      <span class="fact"><b>{fmt(tally.yours)}</b>of {fmt(inKind.length)} yours</span>
      {#if tally.ready != null}<span class="fact"><b>{fmt(tally.ready)}</b>ready to craft</span>{/if}
      {#if tally.open != null}<span class="fact" data-tip="You can take a mission that gives the blueprint"><b>{fmt(tally.open)}</b>you can get now</span>{/if}
    {/if}
  </div>
  {#if parts.length > 1}
    <PartBar
      label="Parts"
      parts={parts.map((p) => {
        const list = inKind.filter((i) => i.part === p);
        const mine = list.filter((i) => i.owned > 0).length;
        return { key: p, name: p, sub: `${mine} of ${list.length}`, fill: (mine / list.length) * 100, tip: p };
      })}
      picked={v.part}
      onpick={(part) => show({ part })}
    />
  {/if}
{/snippet}

{#snippet none()}{/snippet}

<div class="crafting">
  <PageBar title="Crafting" lead={ready && !channel ? undefined : bar} />
  {#if ready && !channel}
    <NoGameData />
  {:else}
    {#if error}<p class="error">{error}</p>{/if}
    <BrowseColumns bind:beside {rail} railLabel="Kinds" {heading} listLabel="Items" {head} picked={!!picked} onback={() => browse.set("sel", "")}>
      {#snippet list()}
        <Surface.Root {descriptor} {browse} selected={item?.key ?? null} class="min-h-0 flex-1">
          <Surface.List {status} sample={SAMPLE} scroll={scroller} header={none}>
            {#snippet row(i: PlacedItem)}
              <ItemLine item={i} selected={i.key === item?.key} under={byPart || !!v.part} onclick={() => browse.set("sel", i.key)} />
            {/snippet}
          </Surface.List>
        </Surface.Root>
      {/snippet}
      {#snippet pane()}
        {#if item && channel}
          <RecipePane {item} family={v.sel} {channel} {ways} onback={beside ? undefined : () => browse.set("sel", "")} />
        {:else}
          <div>{#if shown.length}<Placeholder>Pick an item to see its recipe.</Placeholder>{/if}</div>
        {/if}
      {/snippet}
    </BrowseColumns>
  {/if}
</div>

<style>
  .crafting {
    display: flex;
    flex-direction: column;
    --page-gap: 12px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
  .error {
    margin: 0;
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 16px;
    min-height: 32px;
  }
  h2 {
    margin: 0;
  }
  .fact {
    font-size: 0.75rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .fact b {
    margin-right: 5px;
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
</style>
