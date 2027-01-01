<script lang="ts">
  // What you own, a row for each thing. It opens on your gear: what you made,
  // kitted out or can put on whole, which would drown in the rest (decision
  // "My Items holds a place and a kind together"). Typing looks in all of it.
  //
  // Links from outside: `?sel=` names a thing by its tree id, `?q=` a search,
  // `?at=` a place. A named thing is shown wherever it is filed.
  import { untrack } from "svelte";
  import { goto } from "$app/navigation";
  import { Backpack, Layers, Star } from "lucide-svelte";
  import { lookOf } from "$lib/catalog/look";
  import { fmtN, plural, wordsOf } from "$lib/catalog/model";
  import OwnedKinds from "$lib/components/items/OwnedKinds.svelte";
  import OwnedPage from "$lib/components/items/OwnedPage.svelte";
  import { ownedBrowse } from "$lib/components/items/browse";
  import { itemPane, itemRow, type ItemWays } from "$lib/components/items/itemsView";
  import { KINDS, KIND_GROUPS, PARTS, kindOf, partOf } from "$lib/components/items/model/classify";
  import { ITEM_SORTS, fittedBy, groupRows, grouped, isFitted, isGear, ownedItems, rowsOf, searchText, unitsOf, wholeOf, type Row, type Show } from "$lib/components/items/model/owned";
  import { atText, isAt, pickedPlace } from "$lib/components/items/model/places";
  import { isBricked, type ItemNode, type Tree } from "$lib/components/items/model/tree";
  import { whereStore } from "$lib/components/items/where.svelte";
  import { myItemsShipHref } from "$lib/ownedShips";
  import { whenAsked } from "$lib/search/open.svelte";
  import { itemsStore } from "$lib/state/items.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  // The layout shows the page once they are read.
  const tree = $derived(itemsStore.tree as Tree);
  const places = $derived(whereStore.places!);

  const browse = ownedBrowse("", "kind");
  const v = $derived(browse.values);
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  const GEAR = "gear";
  const ALL = "all";
  /** "gear", "all" or a kind. */
  const view = $derived(v.kind || (v.q.trim() ? ALL : GEAR));
  const kind = $derived(KINDS.find((k) => k === view));

  // ── What shows ────────────────────────────────────────────────────────────
  const owned = $derived(ownedItems(tree, v.show as Show));
  const spots = $derived.by(() => {
    const some = new Set(owned.map((n) => places.of(n)?.spot));
    return places.spots.filter((s) => some.has(s));
  });
  // A place that holds nothing any more (an old link, a new reading) is none.
  const at = $derived(pickedPlace(spots, v.at));
  const scope = $derived(at ? v.at : "");
  const fitted = $derived(v.show ? new Map<string, ItemNode[]>() : fittedBy(tree));
  const texts = $derived(new Map(owned.map((n) => [n, ` ${searchText(n, places)} `])));
  const words = $derived(wordsOf(v.q));
  const found = $derived(words.length ? owned.filter((n) => words.every((w) => texts.get(n)!.includes(w))) : owned);
  const here = $derived(scope ? found.filter((n) => isAt(scope, places.of(n))) : found);
  const rows = $derived(rowsOf(here, places, fitted));
  const gear = $derived(rows.filter(isGear));
  const ofKind = $derived(view === GEAR ? gear : kind ? rows.filter((r) => r.kind === kind) : rows);
  const shown = $derived(v.part ? ofKind.filter((r) => r.part === v.part) : ofKind);
  const units = (list: Row[]) => list.reduce((n, r) => n + r.n, 0);

  /** All there is of each thing, for the pane. */
  const whole = $derived.by(() => {
    const out = new Map<string, Row>();
    for (const r of rowsOf(owned, places, fitted)) for (const n of r.nodes) out.set(n.id, r);
    return out;
  });

  // ── The list ──────────────────────────────────────────────────────────────
  const FEW = 4;
  const kindParts = $derived((kind && PARTS[kind]) || []);
  const sort = $derived(ITEM_SORTS.some((s) => s.value === v.sort) ? v.sort : "kind");
  const groups = $derived(
    groupRows(shown, view === ALL ? "" : view, sort, kindParts, KINDS).map((g) => {
      const few = !!g.kind && g.rows.length > FEW + 1;
      return {
        label: g.label,
        count: g.rows.length,
        rows: (few ? g.rows.slice(0, FEW) : g.rows).map((r) => itemRow(r, places)),
        more: few ? { label: `Show all ${fmtN(g.rows.length)}`, press: () => show({ kind: g.kind, part: "" }) } : undefined,
      };
    }),
  );
  const named = $derived.by(() => {
    const n = v.sel ? tree.byId.get(v.sel) : undefined;
    return n?.type === "item" ? wholeOf(n) : null;
  });
  const selected = $derived((named && shown.find((r) => r.nodes.includes(named))?.node.id) || "");

  // ── The kinds and the head ────────────────────────────────────────────────
  const held = $derived(grouped(here, (n) => kindOf(n.item.kind)));
  const ever = $derived(new Set(owned.map((n) => kindOf(n.item.kind))));
  const kinds = $derived([
    {
      name: "",
      kinds: [
        { id: GEAR, name: "Your gear", icon: Star, hue: "var(--primary)", n: gear.length },
        { id: ALL, name: "All items", icon: Layers, hue: "var(--muted-foreground)", n: unitsOf(here) },
      ],
    },
    ...KIND_GROUPS.map((g) => ({ name: g.name, kinds: g.kinds.map((k) => ({ id: k, name: k, ...lookOf(k), n: unitsOf(held.get(k) ?? []), never: !ever.has(k) })) })),
  ]);
  const look = $derived(view === GEAR ? { icon: Star, hue: "var(--primary)" } : kind ? lookOf(kind) : { icon: Backpack, hue: "var(--primary)" });
  const title = $derived(view === GEAR ? "Your gear" : (kind ?? "All items"));
  const figures = $derived.by(() => {
    if (view === GEAR)
      return [
        { value: fmtN(units(gear.filter((r) => r.what === "crafted"))), label: "crafted" },
        { value: fmtN(units(gear.filter((r) => r.what === "kitted"))), label: "kitted" },
        { value: fmtN(gear.filter((r) => r.what === "set").length), label: "full sets" },
      ];
    if (kind === "Armour") {
      const sets = ofKind.filter((r) => r.set && r.set.full.length > 1);
      return [
        { value: fmtN(units(ofKind)), label: "pieces" },
        { value: fmtN(sets.filter((r) => r.full).length), label: "full sets" },
        { value: fmtN(sets.filter((r) => !r.full).length), label: "sets started" },
      ];
    }
    const on = ofKind.reduce((n, r) => n + r.ships.reduce((m, s) => m + s.n, 0), 0);
    return [{ value: fmtN(units(ofKind)), label: "held" }, { value: fmtN(ofKind.length), label: "different" }, ...(on ? [{ value: fmtN(on), label: "more fitted on ships" }] : [])];
  });
  const parts = $derived.by(() => {
    if (!kind || !kindParts.length) return [];
    const some = new Set(owned.filter((n) => kindOf(n.item.kind) === kind).map((n) => partOf(n.item.kind, kind)));
    const lists = kindParts.filter((p) => some.has(p)).map((name) => ({ name, rows: ofKind.filter((r) => r.part === name) }));
    const most = Math.max(1, ...lists.map((p) => units(p.rows)));
    return lists.map(({ name, rows }) => {
      if (kind !== "Armour") return { key: name, name, sub: fmtN(units(rows)), fill: (units(rows) / most) * 100, tip: `${name}: ${fmtN(units(rows))} held` };
      const sets = rows.filter((r) => r.set && r.set.full.length > 1);
      const full = sets.filter((r) => r.full).length;
      return { key: name, name, sub: sets.length ? `${full} of ${sets.length} sets full` : "None here", fill: sets.length ? (full / sets.length) * 100 : 0, tip: `${name}: ${full} of ${plural(sets.length, "set")} full` };
    });
  });

  // ── The places ────────────────────────────────────────────────────────────
  // What the list shows, counted at every place and at each of its areas.
  const ofView = $derived(!kind ? found : found.filter((n) => kindOf(n.item.kind) === kind && (!v.part || partOf(n.item.kind, kind) === v.part)));
  const counts = $derived.by(() => {
    const count = (list: ItemNode[]) => (view === GEAR ? rowsOf(list, places).filter(isGear).length : unitsOf(list));
    const out = new Map([["", count(ofView)]]);
    for (const key of ["spot", "area"] as const) for (const [id, list] of grouped(ofView, (n) => places.of(n)?.[key].id)) if (id) out.set(id, count(list));
    return out;
  });

  // ── What typing finds beside the rows, and an empty list ──────────────────
  const offers = $derived([
    {
      title: "Kinds",
      rows: !v.q
        ? []
        : KINDS.flatMap((k) => {
            const list = owned.filter((n) => kindOf(n.item.kind) === k && isAt(scope, places.of(n)));
            return [
              { key: k as string, label: k as string, n: unitsOf(list), icon: lookOf(k).icon as unknown, pick: () => show({ q: "", kind: k, part: "" }) },
              ...(PARTS[k] ?? []).filter((p) => p !== "Other").map((p) => ({ key: `${k}|${p}`, label: k === "Armour" ? `${p} armour` : p, n: unitsOf(list.filter((n) => partOf(n.item.kind, k) === p)), icon: lookOf(k).icon as unknown, pick: () => show({ q: "", kind: k, part: p }) })),
            ];
          }).filter((r) => r.n),
    },
  ]);
  const empty = $derived.by(() => {
    const where = at ? ` ${atText(at)}` : "";
    const what = v.q.trim() ? `Nothing called “${v.q.trim()}”` : view === GEAR ? "None of your gear is" : `No ${(v.part || kind || "items").toLowerCase()}`;
    if (view !== ALL) return { text: view === GEAR && !where ? "You have nothing crafted, kitted or full yet" : `${what}${where}`, label: "Look in all items", press: () => show({ kind: ALL, part: "" }) };
    return at ? { text: `${what}${where}`, label: "Look everywhere", press: () => show({ at: "" }) } : { text: what, label: "Show everything", press: () => show({ q: "", kind: ALL, part: "", show: "" }) };
  });

  const filters = $derived([
    {
      id: "show",
      label: "Show",
      wide: true,
      value: v.show,
      options: [
        { value: "", label: "Stored and on you" },
        { value: "ships", label: "Fitted on ships too" },
        { value: "bricked", label: "Bricked ones too" },
      ],
    },
  ]);

  // ── Where the pane leads ──────────────────────────────────────────────────
  /** Show a thing wherever it is filed: what hides it is taken away. */
  function open(id: string) {
    const n = tree.byId.get(id);
    if (n?.type !== "item" || n.item.resource) return;
    const thing = wholeOf(n);
    const as: Show = isBricked(thing) ? "bricked" : isFitted(thing) ? "ships" : "";
    browse.setMany({ q: "", at: "", part: "", kind: kindOf(thing.item.kind), show: as || v.show, sel: id });
  }
  const ways = $derived<ItemWays>({
    at: (id) => browse.set("at", id),
    open,
    ship: (id) => void goto(myItemsShipHref(id.replace(/^ship:/, ""))),
    crafting: settingsStore.current?.enabled_modules.includes("crafting") ?? false,
  });
  const paneOf = (key: string) => {
    const r = whole.get(key);
    return r ? itemPane(r, places, ways) : null;
  };

  const openLinked = () => {
    if (v.sel && !selected) open(v.sel);
  };
  untrack(openLinked);
  whenAsked(openLinked);
</script>

{#snippet rail(close: () => void)}
  <OwnedKinds
    groups={kinds}
    picked={view}
    onpick={(kind) => {
      close();
      show({ kind, part: "" });
    }}
  />
{/snippet}

<OwnedPage
  {browse}
  {title}
  {...look}
  {figures}
  placeholder="Name, kind or place"
  noun="Items"
  railLabel="Kinds"
  kinds={rail}
  {spots}
  sky={whereStore.sky}
  count={(at) => counts.get(at) ?? 0}
  {filters}
  {offers}
  shown={plural(shown.length, "thing")}
  sorts={ITEM_SORTS}
  {parts}
  partsLabel="Kinds within"
  {groups}
  {selected}
  {paneOf}
  {empty}
  onfilter={(_, value) => show({ show: value })}
/>
