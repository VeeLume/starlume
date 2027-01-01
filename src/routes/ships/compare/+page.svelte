<script lang="ts">
  // Up to four ships beside each other, or loadouts of one ship: drawn to one
  // scale, their ratings, and every figure with a bar against the best. Which
  // ones is in the store, so the list's tray and this page agree.
  import { Button, Segmented, Select } from "@veelume/ui";
  import { Armchair, Crosshair, Gauge, Plus, Radar, Shield, Wrench, X } from "lucide-svelte";
  import type { ShipRowView } from "$lib/bindings";
  import PageBar from "$lib/components/PageBar.svelte";
  import RatingTiles from "$lib/modules/ships/RatingTiles.svelte";
  import ScaleHolo from "$lib/modules/ships/ScaleHolo.svelte";
  import ShipMenu from "$lib/modules/ships/ShipMenu.svelte";
  import ShipPicture from "$lib/modules/ships/ShipPicture.svelte";
  import { loadoutOptions } from "$lib/modules/ships/loadouts";
  import { ROWS, compareParts, compareRow, metresWide, sideOf } from "$lib/modules/ships/model/compare";
  import { dataStore } from "$lib/state/data.svelte";
  import { COMPARE_MOST, DRAFT, changesOf, dropCompared, loadCompared, loadLoadouts, loadOwned, shipsCompare, shipsCompared, shipsFleet, shipsMarket, shipsStore, shipsUi, toggleCompare } from "$lib/state/ships.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  const channel = $derived(dataStore.channel);
  const ships = $derived(shipsStore.ships ?? []);
  const row = $derived(new Map(ships.map((s) => [s.guid, s])));
  const fleet = $derived(shipsFleet.view);

  // ── What is compared ──────────────────────────────────────────────────────
  let loadouts = $state(false);
  let only = $state(false);
  let fromSide = $state(false);
  const one = $derived(row.get(shipsCompare.one || shipsUi.ship || shipsCompare.ships[0] || "") ?? null);
  const options = (ship: string) => [...loadoutOptions(ship), ...(changesOf(ship) ? [{ value: DRAFT, label: "As on Build" }] : [])];
  const ofOne = $derived(one ? options(one.guid) : []);
  const shownOfOne = $derived(ofOne.filter((o) => !shipsCompare.without[one?.guid ?? ""]?.includes(o.value)).slice(0, COMPARE_MOST));
  interface Entry {
    ship: ShipRowView;
    id: string;
    name: string;
  }
  const entries = $derived<Entry[]>(
    loadouts
      ? one
        ? shownOfOne.map((o) => ({ ship: one, id: o.value, name: o.label }))
        : []
      : shipsCompare.ships.flatMap((g) => {
          const ship = row.get(g);
          return ship ? [{ ship, id: shipsCompare.loadout[g] ?? "stock", name: ship.name }] : [];
        }),
  );
  $effect(() => {
    if (!channel) return;
    for (const g of new Set(entries.map((e) => e.ship.guid).concat(one ? [one.guid] : []))) {
      void loadLoadouts(g);
      void loadOwned(channel, g);
    }
  });
  $effect(() => {
    if (channel) for (const e of entries) void loadCompared(channel, e.ship.guid, e.id);
  });
  $effect(() => dropCompared);

  const loaded = $derived(entries.map((e) => shipsCompared.of(e.ship.guid, e.id)));
  const ready = $derived(entries.length > 0 && loaded.every(Boolean));
  const sides = $derived(ready ? entries.map((e, i) => sideOf(e.ship, loaded[i]!.page, shipsMarket.of(e.ship.guid), fleet?.hulls ?? [])) : []);
  const ICONS: Record<string, { icon: typeof Shield; hue: string }> = {
    weapons: { icon: Crosshair, hue: "var(--hue-apricot)" },
    defence: { icon: Shield, hue: "var(--hue-sky)" },
    flight: { icon: Gauge, hue: "var(--hue-teal)" },
    signature: { icon: Radar, hue: "var(--primary)" },
    room: { icon: Armchair, hue: "var(--hue-sand)" },
  };
  const groups = $derived(
    ROWS.map((g) => ({ ...g, ...ICONS[g.id], rows: g.rows.flatMap((r) => compareRow(r, sides) ?? []).filter((r) => !only || r.differs) })).filter((g) => g.rows.length),
  );
  const parts = $derived(loadouts && ready ? compareParts(loaded.map((l) => l!.page)).filter((r) => !only || r.differs) : []);

  // ── The drawings ──────────────────────────────────────────────────────────
  const holo = $derived(settingsStore.current?.ship_holo ?? false);
  let width = $state(0);
  const HIGH = 250;
  const scale = $derived(
    metresWide(
      entries.map((e, i) => loaded[i]?.page.summary.hull.dimensions ?? null),
      fromSide,
      (width || 400) / HIGH,
    ),
  );

  const bases = $derived(ships.filter((s) => !s.base));
  const more = $derived(ships.filter((s) => !shipsCompare.ships.includes(s.guid)).map((s) => ({ value: s.guid, label: s.name })));
  function leave(e: Entry) {
    if (!loadouts) return toggleCompare(e.ship.guid);
    shipsCompare.without[e.ship.guid] = [...(shipsCompare.without[e.ship.guid] ?? []), e.id];
  }
  const hidden = $derived(ofOne.filter((o) => !shownOfOne.includes(o)));
  function add(id: string) {
    if (!loadouts) return toggleCompare(id);
    const ship = one!.guid;
    const shown = shownOfOne.map((o) => o.value);
    // With no room left the first one goes, as in the list.
    const keep = [...shown, id].slice(-COMPARE_MOST);
    shipsCompare.without[ship] = ofOne.map((o) => o.value).filter((v) => !keep.includes(v));
  }
</script>

{#snippet views()}
  <div class="tabs" role="tablist" aria-label="Compare">
    <button type="button" role="tab" class="tab" class:active={!loadouts} aria-selected={!loadouts} onclick={() => (loadouts = false)}>Ships</button>
    <button type="button" role="tab" class="tab" class:active={loadouts} aria-selected={loadouts} onclick={() => (loadouts = true)}>Loadouts of one ship</button>
  </div>
{/snippet}
{#snippet lead()}
  <div class="lead">
    {#if loadouts}<ShipMenu ships={bases} value={one?.base ?? one?.guid ?? ""} onpick={(g) => (shipsCompare.one = g)} />{/if}
  </div>
{/snippet}

<PageBar title="Compare" start={views} {lead}>
  <Button variant={only ? "primary" : "secondary"} onclick={() => (only = !only)}>{only ? "Show everything" : "Only what differs"}</Button>
  {#if loadouts ? hidden.length : true}
    <Select label={loadouts ? "Add a loadout" : "Add a ship"} placeholder={loadouts ? "Add a loadout" : "Add a ship"} options={loadouts ? hidden : more} value="" onchange={add} />
  {/if}
</PageBar>

<div class="body">
  {#if !entries.length}
    <div class="empty">
      <Plus size={22} />
      <p>{loadouts ? "Pick a ship above to see its loadouts beside each other." : "Add two ships above, or pick them with the scales in the list of all ships."}</p>
    </div>
  {:else}
    <div class="grid" style:--n={entries.length}>
      <div class="side">
        {#if holo}
          <Segmented
            options={[
              { value: "above", label: "Above" },
              { value: "side", label: "Side" },
            ]}
            value={fromSide ? "side" : "above"}
            onchange={(v) => (fromSide = v === "side")}
          />
          <small>One line every {scale.step} m</small>
        {/if}
      </div>
      {#each entries as e, i (e.ship.guid + e.id)}
        <div class="pic" style:height="{HIGH}px">
          {#if i === 0}<span class="measure" bind:clientWidth={width}></span>{/if}
          {#if holo && (!loaded[i] || loaded[i]?.scene)}<ScaleHolo scene={loaded[i]?.scene ?? null} wide={scale.wide} step={scale.step} side={fromSide} />{:else}<ShipPicture ship={e.ship} large />{/if}
        </div>
      {/each}

      <div class="heads">
        <span></span>
        {#each entries as e (e.ship.guid + e.id)}
          <div class="head">
            <div>
              <h2>{e.name}</h2>
              <p>{#if loadouts}<span>{e.ship.name}</span>{:else}{#each [e.ship.role, e.ship.manufacturer].filter(Boolean) as x (x)}<span>{x}</span>{/each}{/if}</p>
            </div>
            {#if !loadouts}<Select label="Loadout of {e.name}" options={options(e.ship.guid)} value={e.id} onchange={(id) => (shipsCompare.loadout[e.ship.guid] = id)} />{/if}
            <button type="button" class="x" aria-label="Leave out {e.name}" data-tip="Leave out" onclick={() => leave(e)}><X size={16} /></button>
          </div>
        {/each}
      </div>

      <span></span>
      {#each entries as e, i (e.ship.guid + e.id)}
        <div class="tiles">
          {#if sides[i] && fleet}<RatingTiles ratings={fleet.rate(e.ship.guid, sides[i].figures)} cls={fleet.classOf(e.ship.guid)} count={fleet.count} small />{/if}
        </div>
      {/each}

      {#if parts.length}
        <h3 style:--hue="var(--hue-rose)"><Wrench size={17} />Parts</h3>
        {#each parts as p (p.id)}
          <div class="line parts" class:same={!p.differs}>
            <span>{p.label}</span>
            {#each p.sides as list, i (i)}
              <span class="list" class:other={p.differs && i > 0 && JSON.stringify(list) !== JSON.stringify(p.sides[0])}>
                {#each list as x (x.item)}<b data-tip={x.name}><i>S{x.size}</i>{x.count > 1 ? `${x.count}× ` : ""}{x.name}</b>{:else}–{/each}
              </span>
            {/each}
          </div>
        {/each}
      {/if}

      {#each groups as g (g.id)}
        {@const Icon = g.icon}
        <h3 style:--hue={g.hue}><Icon size={17} />{g.label}</h3>
        {#each g.rows as r (r.row.key)}
          <div class="line" style:--hue={g.hue} data-tip={r.row.hint}>
            <span>{r.row.label}</span>
            {#each r.cells as c, i (i)}
              <span class="cell" class:best={c.best}><b>{c.text}</b><i><u style:width="{c.share * 100}%"></u></i></span>
            {/each}
          </div>
        {/each}
      {/each}
      {#if ready && only && !groups.length && !parts.length}<p class="none">Nothing differs.</p>{/if}
      {#if !ready}<p class="none">Reading the ships…</p>{/if}
    </div>
  {/if}
</div>

<style>
  .lead {
    display: flex;
    flex: 1;
  }
  .body {
    container-type: inline-size;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 90px 20px;
    color: var(--text-dim);
  }
  .grid {
    display: grid;
    grid-template-columns: 180px repeat(var(--n), minmax(0, 1fr));
    column-gap: 18px;
    min-width: calc(180px + var(--n) * 260px);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  /* One to three are not stretched over the whole page. */
  .grid {
    max-width: calc(200px + var(--n) * 620px);
  }
  .side {
    display: grid;
    align-content: center;
    justify-items: start;
    gap: 10px;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .pic {
    position: relative;
    min-width: 0;
    border-radius: 12px;
  }
  .measure {
    position: absolute;
    inset: 0;
    visibility: hidden;
  }
  /* Stays while the figures scroll: whose column it is. */
  .heads {
    position: sticky;
    top: 0;
    z-index: 2;
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    padding: 12px 0 8px;
    background: var(--background);
  }
  .head {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-width: 0;
  }
  .head > div:first-child {
    flex: 1;
    min-width: 0;
  }
  h2 {
    margin: 0;
    font: 700 1.25rem / 1.2 var(--font-display);
    color: var(--text-strong);
  }
  .head p {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
    margin: 3px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .x {
    all: unset;
    display: grid;
    place-items: center;
    width: 30px;
    height: 36px;
    border-radius: var(--radius);
    color: var(--text-dim);
    cursor: pointer;
  }
  .x:hover {
    background: var(--secondary);
    color: var(--text);
  }
  .x:focus-visible {
    outline: 2px solid var(--primary);
  }
  .tiles {
    min-width: 0;
    min-height: 190px;
  }
  h3 {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 18px 0 2px;
    font: 700 1.125rem / 1.4 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
  }
  .line {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    align-items: center;
    min-height: 30px;
    border-radius: 6px;
  }
  .line:hover {
    background: var(--secondary);
  }
  .line > span:first-child {
    color: var(--text-dim);
  }
  .cell {
    display: grid;
    grid-template-columns: 5.5rem minmax(0, 1fr);
    gap: 10px;
    align-items: center;
    padding-right: 10px;
  }
  .cell b {
    font-weight: 500;
  }
  .cell.best b {
    font-weight: 700;
    color: var(--text-strong);
  }
  .cell i {
    height: 5px;
    border-radius: 3px;
    background: color-mix(in oklab, var(--foreground) 10%, transparent);
  }
  .cell u {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: color-mix(in oklab, var(--hue) 34%, var(--background));
  }
  .best u {
    background: color-mix(in oklab, var(--hue) 88%, var(--foreground));
  }
  .parts {
    align-items: start;
    padding-block: 4px;
  }
  .list {
    display: grid;
    min-width: 0;
    gap: 2px;
    padding: 2px 8px;
    border-radius: 6px;
  }
  .list b {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .list i {
    display: inline-block;
    min-width: 1.9rem;
    font-size: 0.75rem;
    font-style: normal;
    font-weight: 700;
    color: color-mix(in oklab, var(--hue-rose) 60%, var(--foreground));
  }
  .other {
    background: color-mix(in oklab, var(--hue-rose) 16%, var(--background));
  }
  .none {
    grid-column: 1 / -1;
    color: var(--text-dim);
  }
</style>
