<script lang="ts">
  // Mission ships: the ships missions can bring, with the parts on them
  // (Firefly note "Mission ships design pass"). A place to find parts no shop
  // sells, so the ships with the most of those lead. The left column narrows
  // the list to a kind of ship, a part and a faction; the three hold together.
  // The game's data says a mission can bring a ship, never how likely.
  //
  // Links from outside: `?sel=` names a ship, `?q=` a search.
  import type { Snippet } from "svelte";
  import { Rocket, ScrollText } from "lucide-svelte";
  import { Placeholder, Surface, createBrowseState, createScroller, sampleRows, type GroupHeader, type Status } from "@veelume/ui";
  import BarLead from "$lib/components/BarLead.svelte";
  import BrowseBar from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import Chip from "$lib/components/browse/Chip.svelte";
  import GroupHead from "$lib/components/browse/GroupHead.svelte";
  import ListHead from "$lib/components/browse/ListHead.svelte";
  import PartBar from "$lib/components/browse/PartBar.svelte";
  import ShipPane from "$lib/components/catalog/ShipPane.svelte";
  import ShipRail, { type Tab } from "$lib/components/catalog/ShipRail.svelte";
  import ShipRow from "$lib/components/catalog/ShipRow.svelte";
  import { lookOf, shipLook } from "$lib/catalog/look";
  import { fmtN, plural } from "$lib/catalog/model";
  import { SHIP_KINDS, SHIP_SORTS, findShips, groupShips, narrowShips, partGroups, shipFactions, shipParts, wantedOf, type Ship, type ShipFilter } from "$lib/catalog/ships";
  import { craftingStore } from "$lib/state/crafting.svelte";
  import { itemCatalog } from "$lib/state/itemCatalog.svelte";
  import { itemsStore } from "$lib/state/items.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    kind: { kind: "one", default: "", narrows: false },
    part: { kind: "one", default: "" },
    carries: { kind: "one", default: "" },
    faction: { kind: "one", default: "" },
    rare: { kind: "one", default: "" },
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: "parts", narrows: false },
  });
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const v = $derived(browse.values);
  /** Another list: what was picked in the old one goes, and the first of the
   *  new one is shown. */
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  const ships = $derived(itemCatalog.ships ?? []);
  const priced = $derived(!!itemCatalog.prices?.fetchedAt);
  const status = $derived<Status>(itemCatalog.ships ? "ready" : itemCatalog.error ? "error" : "loading");

  // ── What shows ────────────────────────────────────────────────────────────
  // Each count leaves out the filter it is for, so it says what a press brings.
  const filter = $derived<ShipFilter>({ kind: v.kind, carries: v.carries, faction: v.faction, rare: priced ? v.rare : "" });
  const found = $derived(findShips(ships, v.q));
  const inKind = $derived(narrowShips(found, filter));
  const shown = $derived(v.part ? inKind.filter((s) => s.part === v.part) : inKind);
  const ofPart = (list: Ship[]) => (v.part ? list.filter((s) => s.part === v.part) : list);

  const countKinds = (list: Ship[]) => {
    const out = new Map([["", list.length]]);
    for (const s of list) out.set(s.kind, (out.get(s.kind) ?? 0) + 1);
    return out;
  };
  const kinds = $derived(countKinds(narrowShips(found, filter, "kind")));
  const parts = $derived(partGroups(ofPart(narrowShips(found, filter, "carries")), priced));
  const factions = $derived(shipFactions(ofPart(narrowShips(found, filter, "faction"))));
  const carried = $derived(v.carries ? ships.flatMap((s) => s.parts).find((p) => p.guid === v.carries) : undefined);
  const faction = $derived(v.faction ? ships.flatMap((s) => s.factions).find((f) => f.key === v.faction) : undefined);

  const total = $derived(ofPart(v.kind ? ships.filter((s) => s.kind === v.kind) : ships).length);
  const count = $derived(status !== "ready" ? "" : shown.length === total ? plural(total, "ship") : `${fmtN(shown.length)} of ${fmtN(total)}`);
  const sort = $derived(SHIP_SORTS.some((s) => s.value === v.sort) ? v.sort : "parts");
  const filters = $derived.by(() => {
    if (!priced) return [];
    const any = ofPart(narrowShips(found, filter, "rare"));
    return [
      {
        id: "rare",
        label: "Parts",
        wide: true,
        value: v.rare ? "yes" : "",
        options: [
          { value: "", label: "Every ship" },
          { value: "yes", label: "Parts not in shops", detail: fmtN(any.filter((s) => s.unsold.length).length) },
        ],
      },
    ];
  });
  function onfilter(id: string, value: string) {
    if (id === "sort") browse.set("sort", value);
    else show({ [id]: value });
  }

  // ── The list ──────────────────────────────────────────────────────────────
  const groups = $derived(groupShips(shown, sort, filter, priced));
  /** A ship as the kit's list knows its rows. */
  type Line = { key: string; title: string; ship: Ship; group: number };
  const lines = $derived(groups.flatMap((g, group) => g.ships.map((ship): Line => ({ key: ship.name, title: ship.name, ship, group }))));
  const descriptor = $derived({
    sources: () => lines,
    derive: (list: Line[]) => list,
    groupBy: [{ key: (r: Line) => String(r.group), label: (k: string) => groups[Number(k)]?.label || "Ships", compare: (a: string, b: string) => Number(a) - Number(b) }],
  });
  /** What the list draws while its first rows are on their way. */
  const SAMPLE = sampleRows(12).map(({ key, title }): Line => {
    const ship = { name: title, role: "nnnnnnnnnnnn", kind: "Other", part: "Other", loadouts: 1, parts: [], unsold: [], missions: 0, factions: [], text: "" };
    return { key, title, ship, group: 0 };
  });
  /** How wide a row's parts may be. */
  let room = $state(0);

  // A list of other ships begins at its top. Its filters as one word: the
  // address also changes with a pick, which must leave the list where it is.
  const scroller = createScroller();
  const listed = $derived(JSON.stringify([filter, v.part]));
  $effect(() => {
    void listed;
    scroller.toStart({ move: "jump" });
  });

  // ── The picked ship ───────────────────────────────────────────────────────
  const picked = $derived(v.sel ? (ships.find((s) => s.name === v.sel) ?? null) : null);
  /** The ship beside the list; else in its place, once one is picked. */
  let beside = $state(true);
  const opened = $derived(picked ?? (beside ? (lines[0]?.ship ?? null) : null));

  const myItems = $derived(settingsStore.current?.enabled_modules.includes("items") ?? false);
  const heldOf = (guids: string[]) => (myItems ? guids.reduce((n, g) => n + (itemsStore.held.get(g) ?? 0), 0) : 0);
  const items = $derived(new Map((itemCatalog.items ?? []).flatMap(({ item }) => item.guids.map((g) => [g, item] as const))));

  // ── The rail and the head ─────────────────────────────────────────────────
  let tab = $state<Tab>(browse.values.carries ? "parts" : browse.values.faction ? "factions" : "ships");
  const title = $derived(v.kind || "Mission ships");
  const look = $derived(v.kind ? shipLook(v.kind) : { icon: Rocket, hue: "var(--primary)" });
  const rare = $derived(inKind.filter((s) => s.unsold.length).length);
  const differing = $derived(new Set(inKind.flatMap((s) => wantedOf(s, priced).map((p) => p.guid))).size);
  const figures = $derived([
    { value: fmtN(inKind.length), label: inKind.length === 1 ? "ship" : "ships" },
    ...(priced && !v.carries ? [{ value: fmtN(rare), label: "with parts no shop sells" }] : []),
    { value: fmtN(differing), label: !priced ? "different parts" : v.carries ? "parts no shop sells" : "such parts" },
  ]);
  /** All the kind has, whatever the filters leave of them, so none moves. With
   *  a part or a faction picked the bars say how many of them have it. */
  const bars = $derived.by(() => {
    if (!v.kind) return [];
    const every = ships.filter((s) => s.kind === v.kind);
    const narrowed = !!(v.carries || v.faction || !priced);
    return shipParts(every).map((name) => {
      const own = (narrowed ? every : inKind).filter((s) => s.part === name);
      const n = narrowed ? inKind.filter((s) => s.part === name).length : own.filter((s) => s.unsold.length).length;
      const what = narrowed ? "are in the list" : "have parts no shop sells";
      return { key: name, name, sub: `${fmtN(n)} of ${fmtN(own.length)}`, fill: own.length ? (n / own.length) * 100 : 0, tip: `${name}: ${fmtN(n)} of ${fmtN(own.length)} ${what}` };
    });
  });

  // Typing also offers the kinds, parts and factions. Picking one takes the
  // words away, so the counts are without them.
  const offeredKinds = $derived(v.q ? countKinds(narrowShips(ships, filter, "kind")) : new Map<string, number>());
  const offers = $derived(
    !v.q
      ? []
      : [
          { title: "Kinds", rows: SHIP_KINDS.map((k) => ({ key: k, label: k, n: offeredKinds.get(k) ?? 0, icon: shipLook(k).icon, pick: () => show({ q: "", kind: k, part: "" }) })) },
          {
            title: "Parts",
            rows: partGroups(ofPart(narrowShips(ships, filter, "carries")), priced).flatMap((g) =>
              g.parts.map(({ part: p, count: n }) => ({
                key: p.guid,
                label: p.name,
                n,
                icon: lookOf(g.name).icon,
                pick: () => {
                  tab = "parts";
                  show({ q: "", carries: p.guid });
                },
              })),
            ),
          },
          {
            title: "Factions",
            rows: shipFactions(ofPart(narrowShips(ships, filter, "faction"))).map((f) => ({
              key: f.key,
              label: f.name,
              n: f.count,
              icon: ScrollText,
              pick: () => {
                tab = "factions";
                show({ q: "", faction: f.key });
              },
            })),
          },
        ],
  );
</script>

{#snippet rail(close: () => void)}
  {@const pick = (patch: Patch) => {
    close();
    show(patch);
  }}
  <ShipRail
    bind:tab
    {kinds}
    {parts}
    {factions}
    {priced}
    kind={v.kind}
    carries={v.carries}
    faction={v.faction}
    onkind={(kind) => pick({ kind, part: "" })}
    oncarries={(carries) => pick({ carries })}
    onfaction={(faction) => pick({ faction })}
  />
{/snippet}

{#snippet chips()}
  {#if carried}<Chip {...lookOf(carried.shelf.name)} name={carried.name} tip="Ships that carry it" onclick={() => show({ carries: "" })} />{/if}
  {#if faction}<Chip icon={ScrollText} hue="var(--hue-sand)" name={faction.name} tip="Ships their missions bring" onclick={() => show({ faction: "" })} />{/if}
{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <ListHead icon={look.icon} hue={look.hue} title={menu ?? title} beside={carried || faction ? chips : undefined} figures={status === "ready" ? figures : []} />
  {#if bars.length > 1}
    <PartBar label="Kinds within" parts={bars} picked={v.part} hue={look.hue} onpick={(part) => show({ part })} />
  {/if}
{/snippet}

{#snippet section(h: GroupHeader<Line>)}<GroupHead label={h.label} count={h.rows.length} />{/snippet}

{#snippet none()}{/snippet}

<BarLead>
  <BrowseBar q={v.q} placeholder="Ship, part or mission" sorts={SHIP_SORTS} {offers} {filters} {count} {sort} onq={(q) => show({ q })} {onfilter} />
</BarLead>

<BrowseColumns
  --browse-pane="clamp(420px, 29.5%, 500px)"
  bind:beside
  {rail}
  railLabel="Ships, parts and factions"
  heading={title}
  listLabel="Mission ships"
  {head}
  picked={!!picked}
  onback={() => browse.set("sel", "")}
>
  {#snippet list()}
    <Surface.Root {descriptor} {browse} selected={opened?.name ?? null} class="min-h-0 flex-1">
      <Surface.List {status} sample={SAMPLE} scroll={scroller} header={none} group={section}>
        {#snippet row(r: Line)}
          <ShipRow bind:room ship={r.ship} selected={r.ship === opened} carries={v.carries} faction={v.faction} {priced} onclick={() => browse.set("sel", r.ship.name)} />
        {/snippet}
      </Surface.List>
    </Surface.Root>
  {/snippet}
  {#snippet pane()}
    {#if opened}
      <ShipPane
        ship={opened}
        {priced}
        carries={v.carries}
        faction={v.faction}
        itemOf={(guid) => items.get(guid)}
        {heldOf}
        owns={craftingStore.owns}
        onback={beside ? undefined : () => browse.set("sel", "")}
      />
    {:else}
      <div>{#if lines.length}<Placeholder>Pick a ship to see its parts and missions.</Placeholder>{/if}</div>
    {/if}
  {/snippet}
</BrowseColumns>
