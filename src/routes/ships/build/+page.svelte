<script lang="ts">
  // Build: one ship on one page, meant to read in one screen with no
  // scrolling. It assumes the ship is known: the part cards (alike parts
  // folded into one line) beside the power panel (sc-vehicles' network as
  // the ship's power screen shows it) and the figures parts and pips
  // change. The hull itself (role, structure, armour, flight, logistics,
  // charts) opens out of the holo. Reads the cooked game data only: no
  // network.
  import { untrack } from "svelte";
  import { Select, type SelectOption } from "@veelume/ui";
  import PageBar from "$lib/components/PageBar.svelte";
  import type { SystemView } from "$lib/bindings";
  import PowerPanel from "$lib/modules/ships/PowerPanel.svelte";
  import SlotCards, { SYSTEMS, change, type Entry, type Fig } from "$lib/modules/ships/SlotCards.svelte";
  import Checkup from "$lib/modules/ships/Checkup.svelte";
  import type { Advice } from "$lib/modules/ships/model/checkup";
  import Targets from "$lib/modules/ships/Targets.svelte";
  import { createBuildBrowse } from "$lib/modules/ships/browse";
  import ChangesMenu from "$lib/modules/ships/ChangesMenu.svelte";
  import RatingTiles from "$lib/modules/ships/RatingTiles.svelte";
  import { changesBetween } from "$lib/modules/ships/model/changes";
  import { damages, figuresOfPage, portsOf, type Gun } from "$lib/modules/ships/model/fight";
  import { getBlueprints } from "$lib/state/catalog.svelte";
  import { craftingStore, loadMarks } from "$lib/state/crafting.svelte";
  import { loadoutOptions } from "$lib/modules/ships/loadouts";
  import { shieldResist } from "$lib/modules/ships/figures";
  import { dataStore } from "$lib/state/data.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { loadPlans, planCraft, planItems, plansStore } from "$lib/state/plans.svelte";
  import LoadoutBar from "$lib/modules/ships/LoadoutBar.svelte";
  import PartPicker from "$lib/modules/ships/PartPicker.svelte";
  import ShipDetails from "$lib/modules/ships/ShipDetails.svelte";
  import ShipHolo from "$lib/modules/ships/ShipHolo.svelte";
  import ShipMenu from "$lib/modules/ships/ShipMenu.svelte";
  import type { BlueprintRowView, ShipPageView, SlotView, StatView } from "$lib/bindings";
  import {
    againstEdits,
    againstOf,
    closePicker,
    loadHome,
    loadOwned,
    shipsHome,
    shipsImages,
    loadPage,
    loadScene,
    loadShipPrices,
    loadWallpaper,
    openShip,
    openPicker,
    pick,
    putBack,
    resetPower,
    setCrafted,
    setLevel,
    shipsCandidates,
    shipsFleet,
    shipsParts,
    shipsPicker,
    shipsScene,
    shipsStore,
    shipsUi,
    toggleOff,
  } from "$lib/state/ships.svelte";

  function findSlot(slots: SlotView[], path: string[]): SlotView | null {
    for (const s of slots) {
      if (s.path.join("/") === path.join("/")) return s;
      const below = findSlot(s.children, path);
      if (below) return below;
    }
    return null;
  }

  /** Where a port is, as the game labels it: the deepest port label along
   *  the path that says more than "Slot" (a gun goes by its gimbal). */
  /** What the ports the picker is open on are called: by their place when it
   *  is one place, else by what they are. */
  function titleOf(slots: SlotView[], targets: string[][], kind: string): string {
    const places = new Set(targets.map((t) => placeOf(slots, t)));
    const [place] = places;
    return (places.size === 1 && place ? place : targets.length > 1 ? kind : findSlot(slots, targets[0])?.name) ?? kind;
  }
  function placeOf(slots: SlotView[], path: string[]): string | null {
    let found: string | null = null;
    let level = slots;
    for (let i = 0; i < path.length; i++) {
      const s = level.find((x) => x.path.join("/") === path.slice(0, i + 1).join("/"));
      if (!s) break;
      if (s.label && s.label !== "Slot") found = s.label;
      level = s.children;
    }
    return found;
  }

  /** The holo opened into the ship's stats: an expansion, so page-local
   *  (frontend rule 7). It stays open across hulls, to compare them. */
  let details = $state(false);
  let holoSlot = $state<HTMLElement>();
  const holo = $derived(settingsStore.current?.ship_holo ?? false);
  /** Plans is on: a crafted part can go there as a craft project. */
  const plansOn = $derived(settingsStore.current?.enabled_modules.includes("plans") ?? false);
  $effect(() => {
    if (plansOn && plansStore.plans === null) void loadPlans();
  });
  /** The ports' part, when they all hold the same one and a blueprint
   *  makes it: what the picker offers to try as crafted. */
  function craftable(slots: SlotView[], targets: string[][]): SlotView | null {
    const held = targets.map((t) => findSlot(slots, t));
    const first = held[0];
    return first?.item && first.blueprint && held.every((h) => h?.item === first.item) ? first : null;
  }
  /** Build: the holo in the middle with the fighting parts left of it and
   *  the running parts right. */
  const FIGHT: Entry[][] = [[["weapons", "turrets"], "missiles", "countermeasures", "shields"]];
  const RUN: SystemView[][] = [["powerPlants", "coolers", "quantum", "radar", "lifeSupport", "fuel", "docked"]];
  let hover = $state<SystemView | null>(null);
  let hoverPorts = $state<string[] | null>(null);
  let hoverLine = $state<string[] | null>(null);
  const channel = $derived(dataStore.channel);
  const ships = $derived(shipsStore.ships);
  const page = $derived(shipsStore.page);

  // The ship picker lists base hulls under their maker; a hull's editions
  // (Mk I / II, Executive, Wikelo specials) are the second picker.
  const allShips = $derived(ships ?? []);
  const row = $derived(ships?.find((s) => s.guid === shipsUi.ship) ?? null);
  const baseOf = $derived(row?.base ?? row?.guid ?? "");
  const editions = $derived(allShips.filter((s) => s.guid === baseOf || s.base === baseOf));
  const editionOptions = $derived<SelectOption[]>(
    editions.map((s) => ({ value: s.guid, label: s.guid === baseOf ? "Standard" : s.name, detail: s.reward ? "reward" : undefined })),
  );
  const shipName = $derived(row?.name ?? "");

  const guns = $derived(new Map((page?.guns ?? []).map((g) => [g.path, g])));

  // None open yet since the start: the one that was open last.
  $effect(() => {
    const c = channel;
    if (c && !shipsUi.ship)
      untrack(async () => {
        await loadHome(c);
        const last = shipsHome.view?.recent.find((g) => shipsStore.ships?.some((s) => s.guid === g));
        if (last && !shipsUi.ship) openShip(last);
      });
  });

  // Recompute when the ship, its edits or the power settings change.
  $effect(() => {
    const c = channel;
    const key = JSON.stringify([shipsUi.ship, shipsUi.edits[shipsUi.ship], shipsUi.mode, shipsUi.off[shipsUi.ship], shipsUi.levels[shipsUi.ship], againstEdits(shipsUi.ship)]);
    if (!c || !shipsUi.ship || !key) return;
    untrack(() => void loadPage(c));
  });

  // The holo draws what is fitted: again when the parts change (the store
  // skips an unchanged loadout, so a power change costs nothing). Once the
  // page is in, for the same reason as below.
  $effect(() => {
    const c = channel;
    const ship = shipsUi.ship;
    const edits = JSON.stringify(shipsUi.edits[ship]);
    if (c && ship && edits !== "" && holo && page?.ship === ship) untrack(() => void loadScene(c));
  });

  // The large picture only when it is what the card shows: while the holo
  // loads the small one holds the place.
  $effect(() => {
    const c = channel;
    const ship = shipsUi.ship;
    if (c && ship && (!holo || shipsUi.picture)) untrack(() => void loadWallpaper(c, ship));
  });

  // Where the open ship is sold and rented (cached UEX prices), and your
  // copies' loadouts in the game (the cached inventory): no network. Once
  // its page is in: then the game data both read is loaded (asked any
  // sooner after a start, the commands failed and never retried).
  $effect(() => {
    const c = channel;
    const ship = shipsUi.ship;
    if (c && ship && page?.ship === ship)
      untrack(() => {
        void loadShipPrices(c, ship);
        void loadOwned(c, ship);
      });
  });

  const powered = $derived(
    new Set([...(page?.power?.columns.flatMap((c) => c.items) ?? []), ...(page?.power?.plants.map((p) => p.path) ?? [])]),
  );


  // ── Compared with ─────────────────────────────────────────────────────────
  const against = $derived(againstOf(shipsUi.ship));
  const againstOptions = $derived(loadoutOptions(shipsUi.ship));
  const beside = $derived(shipsStore.beside && page && shipsStore.beside.ship === page.ship ? shipsStore.beside : null);
  const changes = $derived(page && beside ? changesBetween(page.slots, beside.slots) : []);

  // ── Ratings ───────────────────────────────────────────────────────────────
  const fleet = $derived(shipsFleet.view);
  const figures = $derived(page ? figuresOfPage(page) : null);
  const figuresWas = $derived(beside ? figuresOfPage(beside) : null);
  const ratings = $derived(page && fleet && figures ? fleet.rate(page.ship, figures) : null);
  const ratingsWas = $derived(beside && fleet && figuresWas ? fleet.rate(beside.ship, figuresWas) : undefined);

  // ── Views ─────────────────────────────────────────────────────────────────
  const browse = createBuildBrowse();
  const VIEWS = [
    ["", "Parts"],
    ["targets", "Targets"],
    ["checkup", "Check-up"],
  ] as const;
  const view = $derived(VIEWS.some(([id]) => id === browse.values.view) ? browse.values.view : "");
  function show(id: string) {
    closePicker();
    browse.setMany({ view: id, q: "", kind: "", sel: "" });
  }
  /** What the picker's list is sorted by, when a view sent one there. */
  let sortBy = $state("");
  /** Look for a gun whose shot does more in this one's place. */
  function swapGun(g: Gun) {
    const ports = page ? portsOf(page, g) : [];
    if (!channel || !ports.length) return;
    show("");
    sortBy = "alpha";
    void openPicker(channel, ports);
  }
  $effect(() => {
    if (!shipsPicker.open) sortBy = "";
  });

  /** The check-up's swaps, on the ship. */
  function fit(swaps: Advice[]) {
    for (const s of swaps) if (s.to) pick(s.topic.ports, s.to.part.item);
    browse.set("sel", "");
  }
  function morePartsFor(ports: string[][]) {
    if (!channel) return;
    show("");
    void openPicker(channel, ports);
  }
  async function planSwaps(swaps: Advice[]): Promise<boolean> {
    if (!channel) return false;
    for (const s of swaps) if (s.to && !(await planItems(channel, s.to.part.item, s.to.part.name, s.topic.ports.length - s.to.got.have))) return false;
    return true;
  }

  /** How many ships a gun's shot gets past the armour of. */
  const hurts = $derived(
    fleet
      ? {
          of: fleet.count,
          by: (stats: StatView[]) => {
            const v = (k: string) => stats.find((x) => x.key === k)?.value ?? 0;
            const shot = { physical: v("dmgPhysical"), energy: v("dmgEnergy"), distortion: v("dmgDistortion") };
            return fleet.hulls.filter((h) => damages(shot, h)).length;
          },
        }
      : null,
  );
  /** What your blueprints make, as the picker names a part. */
  let made = $state.raw<BlueprintRowView[]>([]);
  const blueprints = $derived(new Set(made.filter((b) => craftingStore.owns(b.guid)).map((b) => `${b.itemType} ${b.name}`)));
  $effect(() => {
    if (!(shipsPicker.open || view === "checkup") || !channel || made.length) return;
    void loadMarks();
    void getBlueprints(channel).then((r) => (made = Array.isArray(r) ? r : []));
  });

  const fmt = (n: number | null | undefined, d = 0) =>
    n === null || n === undefined ? "–" : n.toLocaleString("en-US", { maximumFractionDigits: d });
  const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, "0")}`;
  /** A trip time's change in whole seconds; shorter is better. */
  const secs = (now: number, before: number) => {
    const c = change(Math.round(now), Math.round(before), -1);
    return c && { ...c, text: `${c.text} s` };
  };

  /** Holo layout: the ship-level figures each system's header line adds
   *  (the old figures panel, handed out to the panels they belong to). */
  const stock = $derived(beside ? { slots: beside.slots, guns: new Map(beside.guns.map((g) => [g.path, g])) } : null);

  const lines = $derived.by(() => {
    const out: Partial<Record<SystemView, Fig[]>> = {};
    if (!page) return out;
    const s = page.summary;
    const was = beside?.summary ?? null;
    if (s.missiles) {
      const m = s.missiles;
      out.missiles = [
        ...(m.maxArmed !== null ? [{ v: `${m.maxArmed}`, u: "per salvo" }] : []),
        ...(m.cooldown !== null ? [{ v: fmt(m.cooldown, 1), u: "s apart" }] : []),
      ];
    }
    const regen = page.power?.shieldRegen ?? s.shieldRegenMax;
    const regenWas = beside ? (beside.power?.shieldRegen ?? beside.summary.shieldRegenMax) : null;
    out.shields = [
      ...(regen !== null ? [{ v: fmt(regen), u: "HP/s", change: change(regen, regenWas) }] : []),
      ...(s.shield?.face ? [{ v: "", u: s.shield.face.toLowerCase() }] : []),
    ];
    if (s.quantum) {
      const q = s.quantum;
      out.quantum = [
        { v: mmss(q.times[64][1]), u: "for 32 Gm", change: was?.quantum ? secs(q.times[64][1], was.quantum.times[64][1]) : null },
        ...(q.rangeGm ? [{ v: fmt(q.rangeGm), u: "Gm range" }] : []),
      ];
    }
    return out;
  });
</script>

{#snippet picker(page: ShipPageView, targets: string[][])}
  {@const at = findSlot(page.slots, targets[0])}
  {@const sys = SYSTEMS.find((x) => x.id === at?.system) ?? SYSTEMS[0]}
  {@const made = craftable(page.slots, targets)}
  <div class="over">
    {#key targets}
      <PartPicker
        title={titleOf(page.slots, targets, sys.label)}
        slots="{targets.length === 1 ? 'One slot' : `${targets.length} slots`}{at?.size ? ` of size ${at.size}` : ''}"
        hue={sys.hue}
        icon={sys.icon}
        list={shipsCandidates.list}
        error={shipsCandidates.error}
        count={targets.length}
        rate={shipsParts.rate}
        {hurts}
        {sortBy}
        {blueprints}
        coolantAsked={page.power?.coolantAsked ?? null}
        tour={page.summary.quantum?.tour ?? null}
        craft={made ? { blueprint: made.blueprint!, quality: at?.crafted?.quality ?? null, slots: at?.crafted?.slots ?? [] } : null}
        {channel}
        plans={plansOn ? { plan: plansStore.craftOf(made?.blueprint ?? "") } : null}
        oncraft={(slots) => setCrafted(targets, slots)}
        oncompare={(byStat) => {
          // The fitted part's qualities per stat: every option is compared
          // crafted at them, and the list follows (the old rows stay up).
          shipsPicker.craft = byStat;
          if (channel) void openPicker(channel, targets);
        }}
        onplan={(slots, parked) => (made?.blueprint ? planCraft(null, made.blueprint, targets.length, slots, parked) : Promise.resolve(false))}
        onpick={(item, craft, one) => pick(one ? targets.slice(0, 1) : targets, item, craft)}
        onclose={closePicker}
      />
    {/key}
  </div>
{/snippet}

{#snippet loadout()}
  <div class="open">
    <ShipMenu ships={allShips.filter((s) => !s.base)} value={baseOf} onpick={openShip} />
    {#if shipsUi.ship && editions.length > 1}
      <Select label="Edition" options={editionOptions} value={shipsUi.ship} onchange={openShip} />
    {/if}
    {#if shipsUi.ship && channel}
      <LoadoutBar {channel} {shipName} />
      <span class="against">Compared with<Select label="Compared with" options={againstOptions} value={against} onchange={(id) => (shipsUi.against[shipsUi.ship] = id)} /></span>
    {/if}
  </div>
{/snippet}

{#snippet views()}
  {#if shipsUi.ship}
    <div class="tabs" role="tablist" aria-label="Build">
      {#each VIEWS as [id, label] (id)}<button type="button" role="tab" class="tab" class:active={view === id} aria-selected={view === id} onclick={() => show(id)}>{label}</button>{/each}
    </div>
  {/if}
{/snippet}

<PageBar title="Build" start={views} lead={loadout}>
  {#if shipsUi.ship}
    <ChangesMenu {changes} name={againstOptions.find((o) => o.value === against)?.label ?? "Stock"} rate={shipsParts.rate} onundo={putBack} />
  {/if}
</PageBar>

<div class="frame">
{#if view === "targets" && page && page.ship === shipsUi.ship}
  {#if fleet && figures}
    <Targets guns={figures.guns} gunsWas={figuresWas?.guns ?? null} hulls={fleet.hulls} ships={allShips} {browse} onswap={swapGun} />
  {:else}<p class="hint">Working out every ship…</p>{/if}
{:else if view === "checkup" && page && page.ship === shipsUi.ship}
  {#if fleet && row && channel}
    <Checkup {channel} ship={row} {fleet} rate={shipsParts.rate} {blueprints} {browse} onfit={fit} onmore={morePartsFor} onplan={plansOn ? planSwaps : null} />
  {:else}<p class="hint">Working out every ship…</p>{/if}
{:else}
{#if page && shipsPicker.open}{@render picker(page, shipsPicker.open.targets)}{/if}
<div class="body" inert={!!shipsPicker.open}>
{#if !shipsUi.ship}
  <p class="hint">No ship is open. Pick one above, or from <a href="/ships">all ships</a>.</p>
{:else if shipsStore.pageError}
  <p class="error">{shipsStore.pageError}</p>
{:else if page && page.ship === shipsUi.ship}
  {@const s = page.summary}
  {@const picture = shipsImages.large.get(shipsUi.ship) ?? shipsImages.byGuid.get(shipsUi.ship)}
  {@const glow = SYSTEMS.find((x) => x.id === hover)?.hue ?? null}
  {#snippet power()}
    {#if page.power}
      <PowerPanel
        power={page.power}
        aimAssist={s.aimAssist}
        crossSection={s.crossSection}
        resist={shieldResist(s.shield)}
        onlevel={setLevel}
        ontoggle={toggleOff}
        onmode={(m) => (shipsUi.mode = m)}
        onreset={resetPower}
      />
    {/if}
  {/snippet}
  {#snippet cards(columns: Entry[][])}
    <SlotCards
      slots={page.slots}
      off={shipsUi.off[shipsUi.ship] ?? []}
      {powered}
      {guns}
      {columns}
      {lines}
      {stock}
      rate={shipsParts.rate}
      selected={shipsPicker.open?.targets[0].join("/") ?? null}
      onpick={(ss) => channel && void openPicker(channel, ss.map((s) => s.path))}
      ontoggle={toggleOff}
      onhover={(s, ports, line) => {
        hover = s;
        hoverPorts = ports;
        hoverLine = line ? ports : null;
      }}
      weaponPool={page.power?.columns.find((c) => c.itemType === "WeaponGun") ?? null}
    />
  {/snippet}
  <!-- The ship in the middle over its power screen; the parts that
       fight on its left, the parts that run it on its right. The holo
       opens the ship's own stats over all of it. -->
  <div class="stage">
    <div class="around" class:under={details}>
      <div class="side left fades" inert={details}>{@render cards(FIGHT)}</div>
      <div class="core">
        <div class="holo-slot" bind:this={holoSlot}>
          <ShipHolo
            {picture}
            name={shipName}
            details={[row?.career, row?.role].filter((x): x is string => !!x)}
            live={holo}
            scene={shipsScene.of(shipsUi.ship)}
            open={details}
            slot={holoSlot}
            hue={glow}
            lit={hoverPorts}
            focus={hoverLine}
            onclick={() => (details = !details)}
          />
        </div>
        <div class="tiles fades" inert={details}>
          {#if ratings && fleet}<RatingTiles {ratings} was={ratingsWas} cls={fleet.classOf(page.ship)} count={fleet.count} small />{/if}
        </div>
        <div class="fades" inert={details}>{@render power()}</div>
      </div>
      <div class="side right fades" inert={details}>{@render cards(RUN)}</div>
    </div>
    {#if details}
      <ShipDetails {page} {row} name={shipName} from={holoSlot} onclose={() => (details = false)} />
    {/if}
  </div>
{:else}
  <p class="hint">Reading the ship…</p>
{/if}
</div>
{/if}
</div>

<style>
  /* The ship, its loadout, and what that is compared with. */
  .open {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .against {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: 6px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .frame {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  /* Everything under the bar scrolls as one. */
  .body {
    container-type: inline-size;
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
  /* Its place is kept while the ratings are worked out. */
  .tiles {
    min-height: 106px;
  }
  /* What the ship sheet lies over. */
  .stage {
    position: relative;
    flex: 1 0 auto;
  }
  /* The holo card, at a fixed height so the power screen starts in view
   * under it. It keeps its place while the holo is expanded. */
  .holo-slot {
    height: clamp(240px, 36vh, 480px);
  }
  /* Build: the ship and its power screen in the middle, the parts around
   * it. The middle column is capped so the parts keep their room. */
  .around {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(560px, 620px) minmax(0, 1fr);
    grid-template-areas: "left core right";
    gap: 14px;
    align-items: start;
  }
  /* The sheet can be shorter than the cards; they go, it doesn't stretch.
   * The holo stays: it is the sheet's centre. */
  .fades {
    transition: opacity 200ms var(--easing);
  }
  .around.under .fades {
    opacity: 0;
  }
  /* A long list of cards must not stretch the expanded holo past the
   * window and push the ship out of view. */
  .around.under {
    height: 0;
    overflow: hidden;
  }
  .side {
    min-width: 0;
  }
  .left {
    grid-area: left;
  }
  .right {
    grid-area: right;
  }
  .core {
    grid-area: core;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  /* Too narrow for three columns: the ship and power side by side on
   * top, the two halves of the parts under them. */
  @container (width < 1400px) {
    .around {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      grid-template-areas:
        "core core"
        "left right";
    }
    .core {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(380px, 46%);
    }
    .tiles {
      grid-row: 2;
      grid-column: 1;
    }
    .core > :last-child {
      grid-row: 1 / 3;
      grid-column: 2;
    }
  }
  .hint {
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .error {
    color: var(--destructive-text);
  }
  /* Over the cards, under the bar: the ship and its loadout stay named. */
  .over {
    position: absolute;
    inset: 0;
    z-index: 30;
  }
</style>
