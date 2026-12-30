<script lang="ts">
  // Contracts: every mission, by the faction that gives it (design pass 3 B,
  // Firefly note 'Contracts design direction'). The factions stand on the left
  // with your rank and what you can take, the picked one's missions in the
  // middle, the picked mission on the right. In a narrower window the factions
  // are a menu, and in a small one the mission takes the list's place.
  //
  // A catalog entry is one place, rank or pay of a mission: the list shows
  // those as one row (model.ts, `foldMissions`), and `?sel=<mission id>` names
  // one version. Links from outside: `?open=<mission id>` shows that mission,
  // `?bp=<blueprint guid>` the missions that can give one blueprint (Crafting,
  // Plans), `?unlock=<mission id>.<gate>` those that count toward one chain
  // gate of a mission (Plans), `?faction=&rank=` what a rank opens (Plans).
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { Placeholder, Popup, Surface, createBrowseState, createScroller, sampleRows, type Status } from "@veelume/ui";
  import { Flag, Hammer, MapPin, Scale } from "lucide-svelte";
  import type { MissionEntryView } from "$lib/bindings";
  import Chevron from "$lib/components/Chevron.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import type { FieldRow, FieldWord } from "$lib/components/WordField.svelte";
  import { whenAsked } from "$lib/search/open.svelte";
  import { blueprintsStore, loadOwnedBlueprints } from "$lib/state/blueprints.svelte";
  import { getMissions } from "$lib/state/catalog.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { loadRunMinutes, sessionStore } from "$lib/state/session.svelte";
  import { loadStanding, standingStore } from "$lib/state/standing.svelte";
  import CatalogBar, { type Filter } from "./CatalogBar.svelte";
  import FactionHead from "./FactionHead.svelte";
  import FactionRail from "./FactionRail.svelte";
  import MissionLine from "./MissionLine.svelte";
  import MissionPane from "./MissionPane.svelte";
  import ScopeHead from "./ScopeHead.svelte";
  import {
    blueprintChance,
    factionOf,
    factionsOf,
    foldMissions,
    groupMissions,
    missionTitle,
    oddsText,
    plainText,
    regionKey,
    SORTS,
    sortMissions,
    type MissionRow,
    type You,
  } from "./model";

  let missions = $state.raw<MissionEntryView[]>([]);
  let error = $state("");
  let ready = $state(false);
  let loading = $state(false);

  const browse = createBrowseState({
    q: { kind: "text" },
    faction: { kind: "one", default: "", narrows: false },
    rank: { kind: "one", default: "" },
    status: { kind: "one", default: "" },
    system: { kind: "one", default: "" },
    category: { kind: "one", default: "" },
    gives: { kind: "one", default: "" },
    region: { kind: "one", default: "" },
    legal: { kind: "one", default: "" },
    share: { kind: "one", default: "" },
    repeat: { kind: "one", default: "" },
    bp: { kind: "one", default: "", narrows: false },
    unlock: { kind: "one", default: "", narrows: false },
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: "pays", narrows: false },
  });
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const v = $derived(browse.values);
  /** Another list: what was picked in the old one goes, and the first of the
   *  new one is shown. */
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });
  const NOTHING: Patch = { q: "", faction: "", rank: "", status: "", system: "", category: "", gives: "", region: "", legal: "", share: "", repeat: "", bp: "", unlock: "" };

  // ── The missions, and what they are to you ────────────────────────────────
  const you = $derived<You | null>(
    standingStore.known ? { rows: standingStore.rows, completed: standingStore.completed, tags: standingStore.tags } : null,
  );
  const rows = $derived(foldMissions(missions, you));
  const factions = $derived(factionsOf(rows, you));
  const faction = $derived(v.faction ? (factions.find((f) => f.name === v.faction) ?? null) : null);
  const rank = $derived(v.rank && faction?.ladder ? faction.ladder.ranks.indexOf(v.rank) : -1);

  const blueprint = $derived.by(() => {
    if (!v.bp) return null;
    const hit = missions.flatMap((m) => m.blueprint_rewards.flatMap((p) => p.blueprints)).find((b) => b.blueprint_record_guid === v.bp);
    return { guid: v.bp, name: hit?.name ?? "This blueprint" };
  });
  const unlock = $derived.by(() => {
    if (!v.unlock) return null;
    const [id, n = "0"] = v.unlock.split(".");
    const target = missions.find((m) => m.mission_id === id);
    const gate = target?.chain_gates[Number(n)];
    return target && gate ? { target, gate } : null;
  });
  /** The entries a link is about; null without one. */
  const scoped = $derived.by(() => {
    if (blueprint) return missions.filter((m) => blueprintChance(m, blueprint.guid) > 0);
    if (!unlock) return null;
    const count = new Set(unlock.gate.missions.flatMap((c) => c.contracts));
    return missions.filter((m) => m.contracts.some((c) => count.has(c)));
  });

  // ── What shows ────────────────────────────────────────────────────────────
  const words = $derived(v.q.toLowerCase().split(/\s+/).filter(Boolean));
  const RULES: { id: "legal" | "share" | "repeat"; value: string; label: string; test: (r: MissionRow) => boolean }[] = [
    { id: "legal", value: "legal", label: "Legal", test: (r) => r.versions.some((x) => !x.m.illegal) },
    { id: "legal", value: "illegal", label: "Illegal", test: (r) => r.versions.some((x) => x.m.illegal) },
    { id: "share", value: "yes", label: "Can be shared", test: (r) => r.versions.some((x) => x.m.shareable) },
    { id: "repeat", value: "once", label: "Once only", test: (r) => r.versions.some((x) => x.m.once_only) },
  ];
  const rules = $derived(RULES.filter((r) => v[r.id] === r.value));
  const inFaction = (r: MissionRow) =>
    !v.faction || (v.faction === "events" ? r.event : v.faction === "none" ? !r.faction && !r.event : r.faction === v.faction);
  /** The picked faction's or the link's, before the search and the filters. */
  const own = $derived((scoped ? foldMissions(scoped, you) : rows).filter(inFaction));
  const searched = $derived(
    own.filter((r) => (!v.region || r.regions.has(v.region)) && rules.every((x) => x.test(r)) && words.every((w) => r.text.includes(w))),
  );

  const owns = (g: string) => blueprintsStore.owns(g);
  const knownBps = $derived(blueprintsStore.fetchedAt != null);
  type Option = { value: string; label: string; test: (r: MissionRow) => boolean };
  /** Values of the missions, the most frequent first. */
  const frequent = (list: MissionRow[], of: (r: MissionRow) => Iterable<string>) => {
    const n = new Map<string, number>();
    for (const r of list) for (const x of of(r)) n.set(x, (n.get(x) ?? 0) + 1);
    return [...n].sort((a, b) => b[1] - a[1]);
  };
  const menus = $derived<{ id: "status" | "system" | "category" | "gives"; label: string; all: string; options: Option[] }[]>([
    ...(you
      ? [
          {
            id: "status" as const,
            label: "For you",
            all: "Every mission",
            options: [
              { value: "open", label: "You can take", test: (r: MissionRow) => r.standing === "open" },
              { value: "shut", label: "Not yet", test: (r: MissionRow) => r.standing !== "open" },
            ],
          },
        ]
      : []),
    {
      id: "system",
      label: "Where",
      all: "Everywhere",
      options: frequent(rows, (r) => r.systems).map(([s]) => ({ value: s, label: s, test: (r) => r.systems.has(s) })),
    },
    {
      id: "category",
      label: "Work",
      all: "Any work",
      options: frequent(own, (r) => [r.work])
        .map(([w]) => ({ value: w, label: w, test: (r: MissionRow) => r.work === w }))
        .sort((a, b) => a.label.localeCompare(b.label)),
    },
    {
      id: "gives",
      label: "Gives",
      all: "Any reward",
      options: [
        // Only once what you own was read: unread, every one looks new.
        ...(knownBps ? [{ value: "new", label: "New blueprints", test: (r: MissionRow) => [...r.blueprints].some((g) => !owns(g)) }] : []),
        { value: "bp", label: "Blueprints", test: (r) => r.blueprints.size > 0 },
        { value: "rep", label: "Rep", test: (r) => r.rep > 0 },
      ],
    },
  ]);
  const passes = (r: MissionRow, but = "") =>
    menus.every((f) => f.id === but || (f.options.find((o) => o.value === v[f.id])?.test(r) ?? true));
  const filters = $derived<Filter[]>(
    menus.map((f) => {
      // What each choice would leave, with the other menus as they are.
      const left = searched.filter((r) => passes(r, f.id));
      return {
        id: f.id,
        label: f.label,
        value: f.options.some((o) => o.value === v[f.id]) ? v[f.id] : "",
        options: [
          { value: "", label: f.all },
          ...f.options.map((o) => ({ value: o.value, label: o.label, detail: fmt(left.filter(o.test).length) })),
        ],
      };
    }),
  );

  const sort = $derived(SORTS.some((s) => s.value === v.sort) ? v.sort : "pays");
  const groups = $derived(groupMissions(sortMissions(searched.filter((r) => passes(r)), sort, sessionStore.runMinutes), faction, rank));
  const shown = $derived(groups.flatMap((g) => g.rows));
  const groupOf = $derived(new Map(groups.flatMap((g, i) => g.rows.map((r) => [r.key, i] as const))));
  const descriptor = $derived({
    sources: () => shown,
    derive: (list: MissionRow[]) => list,
    groupBy: [
      {
        key: (r: MissionRow) => String(groupOf.get(r.key) ?? 0),
        label: (k: string) => groups[Number(k)]?.label ?? "",
        compare: (a: string, b: string) => Number(a) - Number(b),
      },
    ],
  });
  const status = $derived<Status>(error ? "error" : !ready || (loading && missions.length === 0) ? "loading" : "ready");
  const fmt = (n: number) => n.toLocaleString("en-US");
  const count = $derived(
    status !== "ready" ? "" : shown.length === own.length ? `${fmt(own.length)} ${own.length === 1 ? "mission" : "missions"}` : `${fmt(shown.length)} of ${fmt(own.length)}`,
  );

  /** What the list draws while its first rows are on their way. */
  const SAMPLE = sampleRows(12).map(
    ({ key, title }): MissionRow => ({
      ...{ key, title, named: true, faction: "nnnnnnnnnnnn", work: "Mercenary", standing: null, event: false, lo: 0, pay: 100_000, rep: 100 },
      ...{ systems: new Set(), regions: new Set(), blueprints: new Set(), text: "" },
      versions: [
        {
          id: key,
          ids: [key],
          ladder: null,
          m: { mission_id: key, contracts: [], locations: [], blueprint_rewards: [], payout: { calculated: false, fixed: 100_000, estimate: null, buy_in: 0, time_to_complete: 10 } } as unknown as MissionEntryView,
        },
      ],
    }),
  );

  // A list of other missions begins at its top.
  const scroller = createScroller();
  $effect(() => {
    void [v.faction, v.rank, v.status, v.system, v.category, v.gives, v.region, v.legal, v.share, v.repeat, v.bp, v.unlock];
    scroller.toStart({ move: "jump" });
  });

  // ── The picked mission ────────────────────────────────────────────────────
  const picked = $derived(v.sel ? (shown.find((r) => r.versions.some((x) => x.ids.includes(v.sel))) ?? null) : null);
  let width = $state(0);
  /** The factions beside the list; else a menu above it. */
  const wide = $derived(width === 0 || width >= 1120);
  /** The mission beside the list; else in its place, once one is picked. */
  const beside = $derived(width === 0 || width >= 840);
  const mission = $derived(picked ?? (beside ? (shown[0] ?? null) : null));
  const version = $derived(mission && (mission.versions.find((x) => x.ids.includes(v.sel)) ?? mission.versions[0]));
  const names = $derived(new Map(missions.flatMap((m) => (m.faction ? [[m.faction.guid, factionOf(m)] as const] : []))));

  /** Another mission by its id: nothing may hide it, so its faction's whole
   *  list is shown. */
  function openMission(id: string, replace = false) {
    const m = missions.find((x) => x.mission_id === id);
    if (!m) return;
    const to = new URLSearchParams({ faction: m.event_rewards.length ? "events" : (factionOf(m) ?? "none"), sel: id });
    if (sort !== "pays") to.set("sort", sort);
    void goto(`/contracts?${to}`, { replaceState: replace, keepFocus: true, noScroll: true });
  }
  /** Plans and Ctrl+K name a mission (`?open=<id>`). */
  function openLinked() {
    const id = page.url.searchParams.get("open");
    if (id) openMission(id, true);
  }
  whenAsked(openLinked);

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || beside || !picked || e.defaultPrevented) return;
    if ((e.target as HTMLElement | null)?.closest("input, textarea, select, [role=listbox], [role=menu]")) return;
    browse.set("sel", "");
  }

  // ── The field ─────────────────────────────────────────────────────────────
  const blueprints = $derived.by(() => {
    const out = new Map<string, { name: string; n: number }>();
    for (const r of rows)
      for (const g of r.blueprints) {
        const e = out.get(g);
        if (e) e.n += 1;
        else out.set(g, { name: "", n: 1 });
      }
    for (const m of missions) for (const p of m.blueprint_rewards) for (const b of p.blueprints) out.get(b.blueprint_record_guid)!.name ||= b.name ?? "";
    return [...out].filter(([, b]) => b.name).sort((a, b) => a[1].name.localeCompare(b[1].name));
  });
  const offer = (key: string, label: string, n: number, icon: unknown, patch: Patch): FieldRow => ({ key, label, n, icon, pick: () => show({ q: "", ...patch }) });
  const offers = $derived([
    { title: "Factions", rows: factions.map((f) => offer(f.name, f.name, f.missions, Flag, { faction: f.name, rank: "", bp: "", unlock: "" })) },
    { title: "Places", rows: frequent(rows, (r) => r.regions).map(([r, n]) => offer(r, r, n, MapPin, { region: r })) },
    { title: "Blueprints", rows: blueprints.map(([g, b]) => offer(g, b.name, b.n, Hammer, { bp: g, unlock: "", faction: "", rank: "" })) },
    { title: "Rules", rows: RULES.map((r) => offer(r.value, r.label, own.filter(r.test).length, Scale, { [r.id]: r.value })) },
  ]);
  const fieldWords = $derived<FieldWord[]>([
    ...(blueprint ? [{ key: "bp", label: `Gives ${blueprint.name}`, remove: () => show({ bp: "" }) }] : []),
    ...(unlock ? [{ key: "unlock", label: `Opens ${plainText(missionTitle(unlock.target))}`, remove: () => show({ unlock: "" }) }] : []),
    ...(v.region ? [{ key: "region", label: v.region, remove: () => show({ region: "" }) }] : []),
    ...rules.map((r) => ({ key: r.id, label: r.label, remove: () => show({ [r.id]: "" }) })),
  ]);

  const heading = $derived(v.faction === "none" ? "No faction" : v.faction === "events" ? "Events" : v.faction || "All factions");
  let railOpen = $state(false);
  function pickFaction(name: string) {
    railOpen = false;
    show({ faction: name, rank: "", bp: "", unlock: "" });
  }

  onMount(() => {
    void loadOwnedBlueprints();
    void loadStanding();
    void loadRunMinutes();
    void (async () => {
      const channel = await ensureChannel();
      loading = !!channel;
      ready = true;
      if (!channel) return;
      const r = await getMissions(channel);
      loading = false;
      if (typeof r === "string") error = r;
      else missions = r;
      openLinked();
    })();
  });
</script>

<svelte:window {onkeydown} />

{#snippet bar()}
  <CatalogBar
    q={v.q}
    words={fieldWords}
    {offers}
    {filters}
    {count}
    {sort}
    onq={(q) => browse.set("q", q)}
    onfilter={(id, value) => (id === "sort" ? browse.set("sort", value) : show({ [id]: value }))}
  />
{/snippet}

{#snippet rail()}
  <FactionRail {rows} {factions} picked={scoped ? "-" : v.faction} onpick={pickFaction} />
{/snippet}

{#snippet menu()}
  <span class="menu">
    <button type="button" aria-haspopup="dialog" aria-expanded={railOpen} onclick={() => (railOpen = !railOpen)}>{heading}<Chevron open={railOpen} /></button>
    <Popup open={railOpen} onclose={() => (railOpen = false)} label="Factions" class="contracts-rail">{@render rail()}</Popup>
  </span>
{/snippet}

{#snippet nothing()}
  <div class="nothing">
    <p>No mission fits.</p>
    <button type="button" class="link" onclick={() => show({ ...NOTHING, faction: v.faction })}>Show every mission{v.faction ? ` of ${heading}` : ""}</button>
  </div>
{/snippet}

<div class="contracts">
  <PageBar title="Contracts" lead={ready && !dataStore.channel ? undefined : bar} />
  {#if ready && !dataStore.channel}
    <NoGameData />
  {:else}
    {#if error}<p class="error">{error}</p>{/if}
    <div class="cols" class:wide class:beside bind:clientWidth={width}>
      {#if wide}<aside>{@render rail()}</aside>{/if}
      {#if beside || !picked}
        <section aria-label="Missions">
          {#if scoped}
            <div class="head"><ScopeHead missions={scoped} {blueprint} {unlock} /></div>
          {:else if !wide || faction}
            <div class="head">
              {#if faction}
                <FactionHead {faction} {rank} title={wide ? undefined : menu} onrank={(i) => show({ rank: i < 0 ? "" : faction.ladder!.ranks[i] })} />
              {:else}
                {@render menu()}
              {/if}
            </div>
          {/if}
          <div class="list">
            <Surface.Root {descriptor} {browse} selected={mission?.key ?? null} class="min-h-0 flex-1">
              <Surface.List {status} sample={SAMPLE} scroll={scroller} header={none} empty={nothing}>
                {#snippet row(r: MissionRow)}
                  <MissionLine
                    row={r}
                    selected={r === mission}
                    {you}
                    faction={!!faction}
                    odds={blueprint ? oddsText(Math.max(...r.versions.map((x) => blueprintChance(x.m, blueprint.guid, (g) => knownBps && owns(g))))) : ""}
                    onclick={() => browse.set("sel", r.key)}
                  />
                {/snippet}
              </Surface.List>
            </Surface.Root>
          </div>
        </section>
      {/if}
      {#if mission && version}
        <MissionPane
          row={mission}
          {version}
          {you}
          factionName={(guid) => (guid && names.get(guid)) || undefined}
          blueprint={blueprint?.guid}
          onversion={(id) => browse.set("sel", id)}
          onopen={(id) => openMission(id)}
          ongate={(id, gate) => show({ ...NOTHING, unlock: `${id}.${gate}` })}
          onback={beside ? undefined : () => browse.set("sel", "")}
        />
      {:else if beside}
        <div class="blank">{#if status === "ready"}<Placeholder>Pick a mission to see what it asks and gives.</Placeholder>{/if}</div>
      {/if}
    </div>
  {/if}
</div>

{#snippet none()}{/snippet}

<style>
  .contracts {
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
  /* The lists end at the window's edge, as a page that scrolls does. */
  .cols {
    flex: 1;
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    column-gap: 20px;
    min-height: 0;
    margin-bottom: calc(-1 * var(--content-pad));
  }
  .cols.beside {
    grid-template-columns: minmax(0, 1fr) clamp(420px, 36%, 580px);
  }
  .cols.wide {
    grid-template-columns: 252px minmax(0, 1fr) clamp(420px, 36%, 580px);
  }
  aside {
    min-height: 0;
    padding-right: 12px;
    border-right: 1px solid var(--border);
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
  }
  .menu {
    position: relative;
    display: inline-flex;
  }
  .menu > button {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding-inline: 10px;
    margin-left: -10px;
    border-radius: var(--radius);
    font: 600 var(--type-title) / 1.4 var(--font-sans);
    cursor: pointer;
  }
  .menu > button:hover {
    background: var(--secondary);
  }
  .menu > button:focus-visible {
    outline: 2px solid var(--primary);
  }
  .menu :global(.contracts-rail) {
    width: 300px;
    height: min(640px, 70vh);
    padding: 6px 6px 0;
  }
  .list {
    flex: 1;
    display: flex;
    min-height: 0;
    container: missions / inline-size;
  }
  /* The mission is what stands out, so the list lies on the page itself. */
  .list :global([data-region]) {
    border: 0;
    border-radius: 0;
    background: transparent;
  }
  .list :global(li[data-key]) {
    padding-left: 0 !important;
  }
  .list :global(li:not([data-key]) > div) {
    padding-inline: 10px;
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
    color: var(--primary-text);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .link:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
