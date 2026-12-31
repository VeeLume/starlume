<script lang="ts">
  // The rock finder: where rocks spawn and how the calculator's ship fares
  // there, from the game's own spawn rules (mod-mining's generator). By ore (the
  // way to find a spot for the ship) or by place on the left, the rocks as
  // lines on one scale, the picked one beside them, ready to roll. Every line
  // carries the ship's class split (the class table). The selection is the
  // store's session state, so a visit to the calculator keeps it.
  import { goto } from "$app/navigation";
  import { Placeholder, Select } from "@veelume/ui";
  import type { Snippet } from "svelte";
  import type { AreaRockView, AreaView, ClassSharesView, LoadoutView, MiningCatalogView, PlaceNodeView } from "$lib/bindings";
  import BarLead from "$lib/components/BarLead.svelte";
  import BrowseBar, { type Filter } from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import { miningStore, miningUi, rollRock, useLoadout, useRolled } from "$lib/state/mining.svelte";
  import Choice from "./Choice.svelte";
  import { listed, MASS_SCALE, massAt, namesOf, oreName, ownLasers, pct, pickRequest, whereOf, type Pick } from "./format";
  import PlaceTree from "./PlaceTree.svelte";
  import RockLine, { LINE } from "./RockLine.svelte";
  import RockPane from "./RockPane.svelte";

  let { catalog, channel, loadout }: { catalog: MiningCatalogView; channel: string; loadout: LoadoutView } = $props();

  /** A pick waits this long so a quick change of mind rolls once. */
  const ROLL_DEBOUNCE_MS = 150;

  const names = $derived(namesOf(catalog));
  const name = (id: string) => names.get(id) ?? "Unknown";
  const areas = $derived(miningStore.areas?.areas ?? []);
  const areasById = $derived(new Map(areas.map((a) => [a.id, a])));
  const systems = $derived(miningStore.places ?? []);

  // Every node with its parent, by id.
  const nodes = $derived.by(() => {
    const out = new Map<string, { node: PlaceNodeView; parent: PlaceNodeView | null }>();
    const walk = (list: PlaceNodeView[], parent: PlaceNodeView | null) => {
      for (const n of list) {
        out.set(n.id, { node: n, parent });
        walk(n.children, n);
      }
    };
    for (const s of systems) walk(s.nodes, null);
    return out;
  });
  const firstWithRocks = $derived([...nodes.values()].find((x) => x.node.areas.length)?.node ?? null);
  const place = $derived(nodes.get(miningUi.place) ?? null);

  const ores = $derived(
    [...new Set(areas.flatMap((a) => a.rocks.filter((r) => r.rollable).flatMap((r) => r.ores.map((o) => o.element))))]
      .map((id) => ({ id, name: oreName(name(id)) }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  );

  // ── The ship ─────────────────────────────────────────────────────────────
  const saved = $derived(miningStore.state?.saved ?? []);
  const mine = $derived(saved.filter((s) => s.owner === null));
  const based = $derived(mine.find((s) => s.id === miningStore.state?.basedOn) ?? null);
  const ship = $derived.by(() => {
    if (!ownLasers(loadout).length) return null;
    const name = based?.name ?? "ship";
    // The classes count the crew aboard too, so the name says so.
    const crew = [...new Set(loadout.lasers.flatMap((l) => (l.crew ? [saved.find((s) => s.id === l.crew)?.owner ?? l.who ?? "crew"] : [])))];
    return crew.length ? `${name} with ${crew.join(" and ")}` : name;
  });
  // The ship's class shares per rock type and area (the class table).
  const classes = $derived(new Map((miningStore.classTable ?? []).map((r) => [`${r.area}|${r.rockType}`, r.classes] as const)));
  const classOf = (areaId: string, rockType: string): ClassSharesView | null => classes.get(`${areaId}|${rockType}`) ?? null;
  const goodOf = (c: ClassSharesView | null) => (c ? c.easy + c.manageable : null);

  // Per ore, how much of what you'd find of it sits in rocks the ship cracks
  // easy or manageable: each rock by its share of its table and how much of
  // the ore it holds, so a trace in another ore's rock barely counts.
  const oreGood = $derived.by(() => {
    const out = new Map<string, number>();
    if (!classes.size) return out;
    const sums = new Map<string, [number, number]>();
    for (const a of areas)
      for (const r of a.rocks) {
        const c = classOf(a.id, r.rockType);
        if (!c || !r.rollable) continue;
        for (const o of r.ores) {
          const w = r.share * o.chance * o.meanShare;
          const s = sums.get(o.element) ?? [0, 0];
          sums.set(o.element, [s[0] + w * (c.easy + c.manageable), s[1] + w]);
        }
      }
    for (const [ore, [g, w]] of sums) if (w > 0) out.set(ore, g / w);
    return out;
  });
  // At a place: each of its tables' good share by rock share, averaged.
  function placeScore(n: PlaceNodeView): number | null {
    if (!ship || !classes.size) return null;
    let sum = 0;
    let k = 0;
    for (const id of n.areas) {
      const a = areasById.get(id);
      if (!a) continue;
      let w = 0;
      let g = 0;
      for (const r of a.rocks) {
        const c = classOf(a.id, r.rockType);
        if (!c) continue;
        w += r.share;
        g += r.share * (c.easy + c.manageable);
      }
      if (w > 0) {
        sum += g / w;
        k++;
      }
    }
    return k ? Math.round((sum / k) * 100) : null;
  }

  // ── The selection ────────────────────────────────────────────────────────
  const area = $derived(areasById.get(miningUi.area) ?? null);
  const rock = $derived(area?.rocks.find((r) => r.rockType === miningUi.rockType) ?? null);
  const pick = $derived(miningUi.pick as Pick);
  /** A line was picked: where there is no room beside the list, the rock takes
   *  its place. */
  let picked = $state(false);
  let beside = $state(true);

  /** The most common rollable rock type of an area. */
  const commonRock = (id: string) =>
    [...(areasById.get(id)?.rocks ?? [])].filter((r) => r.rollable).sort((a, b) => b.share - a.share)[0]?.rockType ?? "";

  // Keep the selection valid as the data and the picks change.
  $effect(() => {
    if (miningUi.mode !== "place") return;
    if (!place && firstWithRocks) miningUi.place = firstWithRocks.id;
    const node = place?.node;
    if (node && node.areas.length && !node.areas.includes(miningUi.area)) {
      miningUi.area = node.areas[0];
      miningUi.rockType = commonRock(node.areas[0]);
    }
  });
  $effect(() => {
    if (area && !rock) miningUi.rockType = commonRock(area.id);
  });
  $effect(() => {
    if (rock && !rock.ores.some((o) => o.element === miningUi.ore)) {
      miningUi.ore = [...rock.ores].sort((a, b) => b.meanShare * b.chance - a.meanShare * a.chance)[0]?.element ?? "";
    }
  });
  $effect(() => {
    if (miningUi.mode === "ore" && !miningUi.ore && ores[0]) selectOre(ores[0].id);
  });

  function selectRock(areaId: string, rockType: string) {
    miningUi.area = areaId;
    miningUi.rockType = rockType;
  }
  function selectOre(id: string) {
    miningUi.mode = "ore";
    miningUi.ore = id;
    picked = false;
    // The first line of the list it opens.
    const first = oreLines(id)[0];
    if (first) selectRock(first.area, first.r.rockType);
  }
  function selectPlace(id: string) {
    miningUi.mode = "place";
    miningUi.place = id;
    picked = false;
  }
  function setMode(mode: "place" | "ore") {
    miningUi.mode = mode;
    picked = false;
    if (mode === "ore" && !miningUi.ore && ores[0]) selectOre(ores[0].id);
  }

  // ── The lines ────────────────────────────────────────────────────────────
  interface Line {
    key: string;
    area: string;
    r: AreaRockView;
    where: string;
    share: number;
    c: ClassSharesView | null;
    /** Every table it stands for: a pick at any of them marks it. */
    at: string[];
  }
  interface Group {
    title: string | null;
    detail: string | null;
    also: string;
    lines: Line[];
  }
  type Sort = "good" | "rich" | "heavy";
  let sorted = $state<Sort>("good");
  const sort = $derived<Sort>(!ship && sorted === "good" ? "rich" : sorted);
  let most = $state(false);

  const inOrder = (lines: Line[], sort: Sort) =>
    [...lines].sort((x, y) =>
      sort === "good"
        ? // By the share too, so a trace of the ore in another ore's rock sinks.
          (goodOf(y.c) ?? 0) * y.share - (goodOf(x.c) ?? 0) * x.share || y.share - x.share
        : sort === "heavy"
          ? (y.r.mass?.max ?? 0) - (x.r.mass?.max ?? 0)
          : y.share - x.share,
    );

  /** The rocks that hold an ore, one line per distribution: tables that roll
   *  the same rocks are one line that lists their places. */
  function oreLines(ore: string): Line[] {
    const by = new Map<string, { at: { a: AreaView; rockType: string }[]; r: AreaRockView; share: number }>();
    for (const a of areas)
      for (const r of a.rocks) {
        const o = r.ores.find((x) => x.element === ore);
        if (!o || !r.rollable) continue;
        const row = by.get(r.dist);
        if (row) row.at.push({ a, rockType: r.rockType });
        else by.set(r.dist, { at: [{ a, rockType: r.rockType }], r, share: o.meanShare });
      }
    return inOrder(
      [...by.values()].map((x) => ({
        key: x.r.dist,
        area: x.at[0].a.id,
        r: x.r,
        where: whereOf(x.at.map((t) => t.a)),
        share: x.share,
        c: classOf(x.at[0].a.id, x.r.rockType),
        at: x.at.map((t) => `${t.a.id}|${t.rockType}`),
      })),
      sort,
    );
  }

  /** `HUR L1` → `L1`. */
  const short = (name: string) => name.split(" ").pop() ?? name;
  /** A place's rocks by what they spawn at: a Lagrange point has its own
   *  table, the gas pockets' and the mining claims'. A table it shares with
   *  other places says where else it holds. */
  function placeGroups(node: PlaceNodeView): Group[] {
    const point = node.kind === "lpoint";
    const linesOf = (a: AreaView): Line[] =>
      inOrder(
        a.rocks.map((r) => ({
          key: `${a.id}|${r.rockType}`,
          area: a.id,
          r,
          where: "",
          share: r.share,
          c: classOf(a.id, r.rockType),
          at: [`${a.id}|${r.rockType}`],
        })),
        sort,
      );
    const also = (a: AreaView) => {
      const others = a.places.filter((p) => p.id !== node.id);
      const code = node.name.split(" ")[0];
      return others.length && node.kind !== "field"
        ? `The same rocks at ${listed(others.map((p) => (point && p.name.startsWith(`${code} `) ? short(p.name) : p.name)))}`
        : "";
    };
    const tables = (ids: string[]) => ids.flatMap((id) => areasById.get(id) ?? []);
    if (point)
      return node.groups.flatMap((g) =>
        tables(g.areas).map((a, i) => ({
          title: i === 0 ? g.title : null,
          detail: i === 0 ? g.detail : null,
          // A pocket's or claim's table is everywhere already.
          also: g.title === null ? also(a) : "",
          lines: linesOf(a),
        })),
      );
    const list = tables(node.areas);
    return list.map((a) => ({ title: list.length > 1 && !a.fromRecord ? a.name : null, detail: null, also: also(a), lines: linesOf(a) }));
  }

  const byOre = $derived(miningUi.mode === "ore");
  const everything = $derived<Group[]>(
    byOre ? [{ title: null, detail: null, also: "", lines: miningUi.ore ? oreLines(miningUi.ore) : [] }] : place ? placeGroups(place.node) : [],
  );
  const crackable = (l: Line) => (goodOf(l.c) ?? 0) >= 0.5;
  const groups = $derived(
    most && ship ? everything.map((g) => ({ ...g, lines: g.lines.filter(crackable) })).filter((g) => g.lines.length) : everything,
  );
  const lines = $derived(groups.flatMap((g) => g.lines));
  const all = $derived(everything.flatMap((g) => g.lines));
  const chosen = $derived(`${miningUi.area}|${miningUi.rockType}`);
  const line = $derived(all.find((l) => l.at.includes(chosen)) ?? null);

  // ── The head ─────────────────────────────────────────────────────────────
  const heading = $derived(byOre ? oreName(name(miningUi.ore)) : (place?.node.name ?? "Places"));
  const score = $derived(byOre ? (oreGood.get(miningUi.ore) ?? null) : place ? (placeScore(place.node) ?? null) : null);
  const facts = $derived.by(() => {
    if (byOre || !place) return [];
    const { node, parent } = place;
    if (node.kind === "field") return [`${node.count} places`];
    if (node.kind === "lpoint")
      return [
        parent ? `Lagrange point of ${parent.name}` : "Lagrange point",
        node.restStop ?? "No rest stop",
        ...(node.count ? [`${node.count} mining claims`] : []),
      ];
    return parent ? [node.kind === "body" ? `Moon of ${parent.name}` : `At ${parent.name}`] : [];
  });

  // ── The bar ──────────────────────────────────────────────────────────────
  let q = $state("");
  const query = $derived(q.trim().toLowerCase());
  const shownOres = $derived(byOre && query ? ores.filter((o) => o.name.toLowerCase().includes(query)) : ores);
  const offers = $derived([
    { title: "Ores", rows: ores.map((o) => ({ key: o.id, label: o.name, pick: () => ((q = ""), selectOre(o.id)) })) },
    {
      title: "Places",
      rows: [...nodes.values()]
        .filter((x) => x.node.areas.length)
        .map(({ node }) => ({
          key: node.id,
          label: node.restStop ? `${node.name}, ${node.restStop}` : node.name,
          pick: () => ((q = ""), selectPlace(node.id)),
        })),
    },
  ]);
  const filters = $derived<Filter[]>(
    ship
      ? [
          {
            id: "most",
            label: "Which rocks",
            value: most ? "most" : "",
            wide: true,
            options: [
              { value: "", label: "All rocks", detail: String(all.length) },
              { value: "most", label: "Mostly crackable", detail: String(all.filter(crackable).length) },
            ],
          },
        ]
      : [],
  );
  const sorts = $derived([
    ...(ship ? [{ value: "good", label: "Best for your ship" }] : []),
    { value: "rich", label: "Richest" },
    { value: "heavy", label: "Heaviest" },
  ]);
  const count = $derived(
    lines.length === all.length ? `${all.length} ${all.length === 1 ? "rock" : "rocks"}` : `${lines.length} of ${all.length} rocks`,
  );

  // ── The roll ─────────────────────────────────────────────────────────────
  // The place quality rolls at: the pane's pick, else the picked place when the
  // area has it, else the area's first place.
  const qualityAt = $derived.by(() => {
    if (!area) return null;
    if (area.places.some((p) => p.id === miningUi.at)) return miningUi.at;
    if (miningUi.mode === "place" && place && area.places.some((p) => p.id === place.node.id)) return place.node.id;
    return area.places[0]?.id ?? null;
  });
  const request = $derived(
    area && rock?.rollable
      ? {
          area: area.id,
          rockType: rock.rockType,
          pick: pickRequest(pick, miningUi.ore, oreName(name(miningUi.ore))).view,
          place: qualityAt,
        }
      : null,
  );
  // The classes depend on the loadout, so it is part of what a roll is for.
  const key = $derived(request ? JSON.stringify([request, loadout.lasers, loadout.gadget]) : "");
  const stale = $derived(miningStore.generating || miningStore.rolledKey !== key);
  $effect(() => {
    const r = request;
    const k = key;
    if (!r || k === miningStore.rolledKey) return;
    const t = setTimeout(() => void rollRock(channel, r, k), ROLL_DEBOUNCE_MS);
    return () => clearTimeout(t);
  });

  function use() {
    if (!rock || !area) return;
    useRolled({
      pick: pickRequest(pick, miningUi.ore, oreName(name(miningUi.ore))).label,
      rockType: rock.name,
      place: miningStore.rolled?.place?.name ?? (miningUi.mode === "place" && place ? place.node.name : area.name),
    });
    void goto("/mining");
  }
  function tune() {
    miningUi.measure = "all";
    miningUi.measureOre = miningUi.ore;
    void goto("/mining/loadouts");
  }
</script>

{#snippet seen()}
  {#if mine.length}
    <Select
      class="menu wide"
      label="Your loadout"
      options={mine.map((s) => ({ value: s.id, label: s.name }))}
      value={based?.id ?? ""}
      placeholder="Not saved"
      onchange={(id) => void useLoadout(id)}
    />
  {/if}
{/snippet}

{#snippet rail(close: () => void)}
  <nav aria-label="Ores and places">
    <div class="modes">
      <Choice
        label="Browse by"
        options={[
          { value: "ore", label: "Ores" },
          { value: "place", label: "Places" },
        ]}
        value={miningUi.mode}
        onchange={(v) => setMode(v as "place" | "ore")}
      />
    </div>
    <div class="scroll" class:pending={miningStore.classTableStale}>
      {#if byOre}
        {#each shownOres as o (o.id)}
          {@const g = oreGood.get(o.id)}
          <button type="button" class="ore" class:on={o.id === miningUi.ore} aria-pressed={o.id === miningUi.ore} onclick={() => (close(), selectOre(o.id))}>
            <span>{o.name}</span>
            {#if ship}<i><u style:width="{(g ?? 0) * 100}%"></u></i><small>{g === undefined ? "" : pct(g)}</small>{/if}
          </button>
        {/each}
      {:else}
        <PlaceTree {systems} q={query} selected={miningUi.place} score={placeScore} onselect={(n) => (close(), selectPlace(n.id))} />
      {/if}
      {#if miningStore.areas && !miningStore.areas.places}
        <p class="note">The places couldn't be read from the game files, so areas show their file names.</p>
      {/if}
    </div>
  </nav>
{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <div class="title">
    {#if menu}{@render menu()}{:else}<h2>{heading}</h2>{/if}
    {#if ship && score !== null}
      <span class="fact"><b>{byOre ? pct(score) : `${score}%`}</b>{byOre ? "of it in rocks" : "of the rocks here"} your {ship} cracks</span>
    {/if}
    {#each facts as f (f)}<span class="fact">{f}</span>{/each}
    {#if byOre}<button type="button" class="link" onclick={tune}>Tune a loadout for it</button>{/if}
  </div>
{/snippet}

{#if miningStore.areasError}
  <p class="error">{miningStore.areasError}</p>
{:else if !miningStore.areas || !miningStore.places}
  <p class="dim">Loading spawn tables…</p>
{:else}
  <BarLead>
    <BrowseBar
      {q}
      placeholder="Ore, place or rest stop"
      {offers}
      before={seen}
      {filters}
      {count}
      {sort}
      {sorts}
      onq={(v) => (q = v)}
      onfilter={(id, v) => (id === "sort" ? (sorted = v as Sort) : (most = v === "most"))}
    />
  </BarLead>
  <BrowseColumns bind:beside {rail} railLabel="Ores and places" {heading} listLabel="Rocks" {head} {picked} onback={() => (picked = false)}>
    {#snippet list()}
      <div class="rocks" class:ship={!!ship} class:pending={miningStore.classTableStale}>
        <div class="cap {LINE}" aria-hidden="true">
          <span>{byOre ? "Rock and where" : "Rock"}</span>
          <span class="num">{byOre ? "Share" : "Of rocks"}</span>
          <span class="span">{#each MASS_SCALE.ticks as [m, l] (m)}<i style:left="{massAt(m)}%">{l}</i>{/each}</span>
          <span class="num most">Mostly</span>
          {#if ship}<span class="split">With your ship</span><span class="num">You crack</span>{/if}
        </div>
        {#each groups as g, i (i)}
          {#if g.title}<p class="group"><b>{g.title}</b>{#if g.detail}<span>{g.detail}</span>{/if}</p>{/if}
          {#each g.lines as l (l.key)}
            <RockLine
              rock={l.r}
              where={l.where}
              share={l.share}
              classes={l.c}
              ship={!!ship}
              on={l === line}
              onclick={() => {
                selectRock(l.area, l.r.rockType);
                picked = true;
              }}
            />
          {/each}
          {#if g.also}<p class="also">{g.also}</p>{/if}
        {:else}
          <p class="also">{all.length ? `Nothing your ${ship} mostly cracks here.` : "No ship rocks here."}</p>
        {/each}
      </div>
    {/snippet}
    {#snippet pane()}
      {#if rock && area}
        <RockPane
          {catalog}
          {rock}
          where={line?.where || area.name}
          good={ship ? goodOf(classOf(area.id, rock.rockType)) : null}
          places={area.places}
          at={qualityAt ?? ""}
          rolled={miningStore.rolled}
          {stale}
          error={miningStore.generateError}
          {pick}
          ore={miningUi.ore}
          {ship}
          onpick={(p) => (miningUi.pick = p)}
          onore={(id) => (miningUi.ore = id)}
          onat={(id) => (miningUi.at = id)}
          onuse={use}
          onback={beside ? undefined : () => (picked = false)}
        />
      {:else}
        <div><Placeholder>Pick a rock to see what it weighs and holds.</Placeholder></div>
      {/if}
    {/snippet}
  </BrowseColumns>
{/if}

<style>
  nav {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .modes {
    padding-bottom: 6px;
  }
  .scroll,
  .rocks {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .scroll {
    padding-bottom: 12px;
  }
  .ore {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 44px 36px;
    gap: 10px;
    align-items: center;
    width: 100%;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .ore:hover {
    background: var(--secondary);
  }
  .ore.on {
    background: var(--accent);
  }
  .ore:focus-visible,
  .link:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .ore span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .ore i {
    height: 4px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--muted);
  }
  .ore u {
    display: block;
    height: 100%;
    background: color-mix(in srgb, var(--success) 70%, transparent);
  }
  .ore small {
    font-size: 0.75rem;
    text-align: right;
    color: var(--text-dim);
  }
  /* The class table is still being worked out for the loadout. */
  .pending :global(.cbar),
  .pending i {
    opacity: 0.4;
    transition: opacity 0.15s;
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
  .link {
    all: unset;
    margin-left: auto;
    font-size: 0.75rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .rocks {
    padding-bottom: 20px;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  /* One layout for the head and every line; a narrower list drops the masses'
     span first, then the ship's split. */
  .rocks :global(.rock-line) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 60px 156px 56px;
    gap: 0 14px;
    align-items: center;
  }
  .rocks.ship :global(.rock-line) {
    grid-template-columns: minmax(0, 1fr) 60px 156px 56px 130px 62px;
  }
  .cap {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: 10px 10px 6px;
    font-size: 0.75rem;
    color: var(--text-dim);
    background: var(--bg);
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .cap .span {
    position: relative;
    height: 16px;
  }
  .cap i {
    position: absolute;
    font-style: normal;
    transform: translateX(-50%);
    white-space: nowrap;
  }
  .group {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 12px;
    margin: 0;
    padding: 16px 10px 4px;
  }
  .group b {
    font-weight: var(--weight-semibold);
  }
  .group span,
  .also,
  .note {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .also,
  .note {
    margin: 0;
    padding: 6px 10px;
  }
  .error {
    margin: 0;
  }
  @container rows (max-width: 719px) {
    .rocks.ship :global(.rock-line) {
      grid-template-columns: minmax(0, 1fr) 52px 56px 110px 62px;
    }
    .rocks.ship :global(.span) {
      display: none;
    }
  }
  @container rows (max-width: 519px) {
    .rocks.ship :global(.rock-line) {
      grid-template-columns: minmax(0, 1fr) 52px 56px 62px;
    }
    .rocks.ship :global(.split) {
      display: none;
    }
  }
</style>
