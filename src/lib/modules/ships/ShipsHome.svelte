<script lang="ts">
  // All ships of the build. The kinds on the left, yours apart from the rest,
  // the list with each ship's ratings in its class, and the picked ship beside
  // it. Ships picked to compare wait under the list. What narrows
  // it is in the address (frontend rule 7). Yours come from the inventory My
  // Items last read, prices from UEX and the pledge store's last lists: no
  // fetch here. Ratings: `model/fleet.ts`.
  import { untrack, type Snippet } from "svelte";
  import { Placeholder, Surface, createBrowseState, createScroller, type GroupHeader } from "@veelume/ui";
  import { ChevronDown, ChevronUp, History, Rocket, Sparkles } from "lucide-svelte";
  import type { ShipRowView, ShipsHomeView } from "$lib/bindings";
  import { shipLook } from "$lib/catalog/look";
  import { fmtN, plural } from "$lib/catalog/model";
  import PageBar from "$lib/components/PageBar.svelte";
  import BrowseBar from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import BrowseRail from "$lib/components/browse/BrowseRail.svelte";
  import GroupHead from "$lib/components/browse/GroupHead.svelte";
  import ListHead from "$lib/components/browse/ListHead.svelte";
  import PieceSwitch from "$lib/components/browse/PieceSwitch.svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import { whenAsked } from "$lib/search/open.svelte";
  import { loadLoadouts, loadOwned, loadShipPrices, loadStockSlots, loadWallpaper, shipsCompare, shipsFleet, shipsMarket, toggleCompare } from "$lib/state/ships.svelte";
  import CompareTray from "./CompareTray.svelte";
  import ShipPane from "./ShipPane.svelte";
  import ShipRow from "./ShipRow.svelte";
  import { byGroup, groupOf } from "./group";
  import { MEASURES, type Measure } from "./model/fleet";
  import { CREW, GET, LIST_KINDS, NEW, PADS, RECENT, SORTS, groupShips, inKind, listShips, narrow, type ListShip } from "./model/list";

  let {
    channel,
    ships,
    home,
    onbuild,
  }: {
    channel: string;
    /** Every ship of the build, editions included. */
    ships: ShipRowView[];
    home: ShipsHomeView | null;
    /** Open a ship on its Build page, on one of its loadouts when named. */
    onbuild: (guid: string, loadout?: string) => void;
  } = $props();

  const browse = createBrowseState({
    q: { kind: "text" },
    own: { kind: "one", default: "" },
    kind: { kind: "one", default: "", narrows: false },
    get: { kind: "one", default: "" },
    maker: { kind: "one", default: "" },
    pad: { kind: "one", default: "" },
    crew: { kind: "one", default: "" },
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: "maker", narrows: false },
    /** "turned": the figure sorted by runs the other way. */
    dir: { kind: "one", default: "", narrows: false },
  });
  const v = $derived(browse.values);
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  const fleet = $derived(shipsFleet.view);
  const byGuid = $derived(new Map(ships.map((s) => [s.guid, s])));
  const all = $derived(listShips(ships, home, (g) => shipsMarket.of(g)));
  const rows = $derived(new Map(all.map((s) => [s.ship.guid, s])));
  const recent = $derived(home?.recent ?? []);

  // ── What shows ────────────────────────────────────────────────────────────
  const yours = $derived(v.own === "yours");
  const found = $derived(narrow(all, { q: v.q, yours, get: v.get, maker: v.maker, pad: v.pad, crew: v.crew }));
  const shown = $derived(found.filter((s) => inKind(s, v.kind, recent)));
  const sort = $derived(SORTS.some((s) => s.value === v.sort) ? v.sort : "maker");
  const groups = $derived(groupShips(shown, sort, v.kind, yours, recent, fleet, v.dir === "turned"));
  /** A column's head sorts by it, and pressed again the other way round. */
  const sortBy = (id: string) => browse.setMany({ sort: id, dir: sort === id && !v.dir ? "turned" : "" });
  /** The rating the list is sorted by: the one a narrow list keeps. */
  const lead = $derived(MEASURES.find((m) => m.id === sort)?.id ?? (null as Measure | null));
  const own = (list: ListShip[]) => list.reduce((n, s) => n + s.owned, 0);

  type Line = ListShip & { key: string; title: string; group: number };
  const lines = $derived(groups.flatMap((g, group) => g.ships.map((s): Line => ({ ...s, key: s.ship.guid, title: s.ship.name, group }))));
  const descriptor = $derived({
    sources: () => lines,
    derive: (list: Line[]) => list,
    groupBy: [{ key: (r: Line) => String(r.group), label: (k: string) => groups[Number(k)]?.label || "Ships", compare: (a: string, b: string) => Number(a) - Number(b) }],
  });
  const scroller = createScroller();
  const listed = $derived(JSON.stringify([v.own, v.kind, v.get, v.maker, v.pad, v.crew, sort, v.dir]));
  $effect(() => {
    void listed;
    scroller.toStart({ move: "jump" });
  });

  let beside = $state(true);
  let wide = $state(true);
  const selected = $derived(rows.has(v.sel) ? v.sel : "");
  const opened = $derived(selected || (beside ? (lines[0]?.ship.guid ?? "") : ""));
  const row = $derived(rows.get(opened) ?? null);
  const editions = $derived.by(() => {
    const base = row && (row.ship.base ?? row.ship.guid);
    return row ? ships.filter((s) => s.guid !== row.ship.guid && (s.guid === base || s.base === base)) : [];
  });
  // What the pane says beyond the list, all from caches.
  $effect(() => {
    const [c, ship] = [channel, opened];
    if (c && ship)
      untrack(() => {
        void loadShipPrices(c, ship);
        void loadOwned(c, ship);
        void loadLoadouts(ship);
        void loadStockSlots(c, ship);
        void loadWallpaper(c, ship);
      });
  });

  // ── The left column and the head ──────────────────────────────────────────
  const count = (kind: string) => found.filter((s) => inKind(s, kind, recent)).length;
  const first = [
    { id: "", name: "All kinds", icon: Rocket },
    { id: NEW, name: "New ships", icon: Sparkles },
    { id: RECENT, name: "Opened lately", icon: History },
  ];
  const kinds = $derived(LIST_KINDS.filter((k) => all.some((s) => s.kind === k)));
  const look = $derived(LIST_KINDS.includes(v.kind) ? shipLook(v.kind) : { icon: first.find((f) => f.id === v.kind)?.icon ?? Rocket, hue: "var(--primary)" });
  const title = $derived(v.kind ? (first.find((f) => f.id === v.kind)?.name ?? v.kind) : yours ? "Your ships" : "All ships");
  const figures = $derived([
    { value: fmtN(shown.length), label: shown.length === 1 ? "ship" : "ships" },
    { value: fmtN(shown.filter((s) => s.market?.buyShops).length), label: "sold in game" },
    { value: fmtN(own(shown)), label: "yours" },
  ]);
  const days = (t: number) => {
    const d = Math.floor((Date.now() / 1000 - t) / 86400);
    return d <= 0 ? "today" : d === 1 ? "yesterday" : `${d} days ago`;
  };
  const note = $derived(home?.ownedAt ? `Yours read ${days(home.ownedAt)}` : home?.owned === null ? "Refresh My Items to see yours" : "");

  // ── The bar ───────────────────────────────────────────────────────────────
  const makers = $derived([...new Set(ships.filter((s) => !s.base).map(groupOf))].sort(byGroup));
  const filters = $derived([
    { id: "maker", label: "Maker", wide: true, value: v.maker, options: [{ value: "", label: "Every maker" }, ...makers.map((m) => ({ value: m, label: m }))] },
    { id: "pad", label: "Landing pad", value: v.pad, options: [{ value: "", label: "Any pad" }, ...PADS.map((p) => ({ value: p, label: `${p} pad` }))] },
    { id: "crew", label: "Crew", value: v.crew, options: [{ value: "", label: "Any crew" }, ...CREW.map(({ value, label }) => ({ value, label }))] },
    { id: "get", label: "Where to get it", value: v.get, options: [{ value: "", label: "Any source" }, ...GET.map(({ value, label }) => ({ value, label }))] },
  ]);
  const offers = $derived([
    { title: "Kinds", rows: kinds.map((k) => ({ key: k, label: k, n: all.filter((s) => s.kind === k && !s.ship.base).length, icon: shipLook(k).icon as unknown, pick: () => show({ q: "", kind: k }) })) },
    { title: "Makers", rows: makers.map((m) => ({ key: m, label: m, n: all.filter((s) => groupOf(s.ship) === m && !s.ship.base).length, icon: Rocket as unknown, pick: () => show({ q: "", maker: m }) })) },
  ]);

  /** Show a ship wherever it stands: what hides it is taken away. */
  function open(guid: string) {
    if (rows.has(guid)) browse.setMany({ q: "", own: "", kind: "", get: "", maker: "", pad: "", crew: "", sel: guid });
  }
  whenAsked((address) => {
    const sel = address.get("sel");
    if (sel) open(sel);
  });

  const compared = $derived(shipsCompare.ships.map((g) => byGuid.get(g)).filter((s): s is ShipRowView => !!s));
</script>

{#snippet search()}
  <BrowseBar
    q={v.q}
    placeholder="Ship, maker or role"
    {offers}
    {filters}
    count={plural(shown.length, "ship")}
    {sort}
    sorts={SORTS}
    onq={(q) => show({ q })}
    onfilter={(id, value) => (id === "sort" ? browse.setMany({ sort: value, dir: "" }) : show({ [id]: value }))}
  />
{/snippet}
<PageBar title="All ships" lead={search} />

{#snippet whose()}
  <div class="whose" style:--hue="var(--primary)">
    <PieceSwitch pieces={["All", "Yours"]} picked={yours ? "Yours" : "All"} marked={[]} mark="" onpick={(p) => show({ own: p === "Yours" ? "yours" : "" })} />
  </div>
{/snippet}

{#snippet rail(close: () => void)}
  {@const pick = (kind: string) => {
    close();
    show({ kind });
  }}
  <BrowseRail label="Kinds of ships" top={whose} {note} read busy={false} onread={null}>
    {#each first as f (f.id)}<RailEntry icon={f.icon} hue="var(--primary)" name={f.name} n={count(f.id)} on={v.kind === f.id} onclick={() => pick(f.id)} />{/each}
    <p class="label">Kinds</p>
    {#each kinds as k (k)}<RailEntry {...shipLook(k)} name={k} n={count(k)} on={v.kind === k} onclick={() => pick(k)} />{/each}
  </BrowseRail>
{/snippet}

{#snippet head(menu: Snippet | undefined)}<ListHead {...look} title={menu ?? title} {figures} />{/snippet}
{#snippet cap(id: string, label: string, tip: string)}
  {@const on = sort === id}
  <!-- Prices start with the lowest, the rest with the highest. -->
  {@const up = (id === "buy") !== (v.dir === "turned")}
  <button type="button" class="cap" class:on aria-label="Sort by {label}{on ? (up ? ', lowest first' : ', highest first') : ''}" data-tip={tip} onclick={() => sortBy(id)}>
    {label}{#if on}<span class="way">{#if up}<ChevronUp size={12} strokeWidth={3} />{:else}<ChevronDown size={12} strokeWidth={3} />{/if}</span>{/if}
  </button>
{/snippet}
{#snippet section(h: GroupHeader<Line>)}<GroupHead label={h.label} count={h.rows.length} />{/snippet}
{#snippet none()}{/snippet}

<div class="ships">
  <BrowseColumns --browse-pane="clamp(420px, 29.5%, 500px)" bind:beside bind:wide {rail} railLabel="Kinds of ships" heading={title} listLabel="Ships" {head} picked={!!selected} onback={() => browse.set("sel", "")}>
    {#snippet list()}
      {#if lines.length}
        <div class="col" class:led={!!lead}>
          <div class="caps">
            <span class="rated">
              <em>Class rating<i></i>all ships</em>
              {#each MEASURES as m (m.id)}{@render cap(m.id, m.label, m.what)}{/each}
            </span>
            <span class="cargo">{@render cap("cargo", "SCU", "Cargo")}</span>
            <span>{@render cap("buy", "aUEC", "Price in game")}</span>
          </div>
          <Surface.Root {descriptor} {browse} selected={opened || null} class="min-h-0 flex-1">
            <Surface.List status="ready" scroll={scroller} header={none} group={section}>
              {#snippet row(r: Line)}
                <ShipRow
                  row={r}
                  ratings={fleet?.of(r.ship.guid)?.ratings ?? null}
                  {lead}
                  selected={r.ship.guid === opened}
                  compared={shipsCompare.ships.includes(r.ship.guid)}
                  onclick={() => browse.set("sel", r.ship.guid)}
                  oncompare={() => toggleCompare(r.ship.guid)}
                />
              {/snippet}
            </Surface.List>
          </Surface.Root>
          {#if compared.length}<CompareTray ships={compared} onremove={toggleCompare} onclear={() => (shipsCompare.ships = [])} />{/if}
        </div>
      {:else}
        <div class="nothing">
          <p>No ship matches.</p>
          <button type="button" onclick={() => show({ q: "", own: "", kind: "", get: "", maker: "", pad: "", crew: "" })}>Show every ship</button>
        </div>
      {/if}
    {/snippet}
    {#snippet pane()}
      {#if row}
        <ShipPane
          {row}
          rated={fleet?.of(opened) ?? null}
          count={fleet?.count ?? 0}
          {editions}
          compared={shipsCompare.ships.includes(opened)}
          back={beside ? undefined : { label: "Ships", press: () => browse.set("sel", "") }}
          onbuild={(loadout) => onbuild(opened, loadout)}
          oncompare={() => toggleCompare(opened)}
          onpick={(guid) => browse.set("sel", guid)}
        />
      {:else}
        <div><Placeholder>Pick a ship to see what it can do and where to get it.</Placeholder></div>
      {/if}
    {/snippet}
  </BrowseColumns>
</div>

<style>
  .ships {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    --ship-columns: 56px minmax(0, 1fr) 18.5rem 3rem 7.75rem 30px;
  }
  .whose {
    padding-bottom: 8px;
  }
  .label {
    margin: 0;
    padding: 14px 10px 4px;
  }
  .col {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  /* Over the columns of the rows. */
  .caps {
    display: grid;
    grid-template-columns: var(--ship-columns);
    column-gap: 13px;
    align-items: end;
    padding: 0 10px 11px;
    /* As wide as the rows, which their scrollbar makes narrower. */
    overflow: hidden;
    scrollbar-gutter: stable;
    scrollbar-width: thin;
    font-size: 0.6875rem;
    color: var(--text-dim);
  }
  .caps > span {
    text-align: right;
  }
  .caps > .rated {
    grid-column: 3;
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 2px 4px;
  }
  .col :global([data-rows]) {
    scrollbar-gutter: stable;
  }
  .cap {
    all: unset;
    position: relative;
    box-sizing: border-box;
    white-space: nowrap;
    cursor: pointer;
  }
  .rated > .cap {
    display: flex;
    justify-content: center;
  }
  .cap:hover {
    color: var(--text);
  }
  .cap.on {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .cap:focus-visible {
    outline: 2px solid var(--primary);
    border-radius: 3px;
  }
  /* Under its word, which stays where it is. */
  .way {
    position: absolute;
    top: 100%;
    left: 50%;
    display: grid;
    translate: -50% -1px;
  }
  em {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-style: normal;
  }
  em i {
    width: 16px;
    height: 3px;
    margin-left: 6px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 80%, transparent);
  }
  .nothing {
    padding: 32px 10px;
  }
  .nothing p {
    margin: 0 0 8px;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .nothing button {
    all: unset;
    font-size: 0.875rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .nothing button:hover {
    text-decoration: underline;
  }
  @container rows (max-width: 799px) {
    .col {
      --ship-columns: 56px minmax(0, 1fr) 17.5rem 7.25rem 30px;
    }
    .cargo {
      display: none;
    }
  }
  @container rows (max-width: 639px) {
    .col {
      --ship-columns: 56px minmax(0, 1fr) 7.25rem 30px;
    }
    .col.led {
      --ship-columns: 56px minmax(0, 1fr) 2.5rem 7.25rem 30px;
    }
    .caps {
      display: none;
    }
  }
</style>
