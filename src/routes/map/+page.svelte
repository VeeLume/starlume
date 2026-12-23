<script lang="ts">
  // Map: floor plans of stations and mission places, made from the player's
  // own game files (UX board "Map", 2026-12-22). A place opens inside the
  // panel; its floors lie above each other on the left, and the buttons on
  // top leave one kind of thing on the plan. The star map the board starts
  // from does not exist yet, so the list of places stands in for it.
  import { onMount, untrack } from "svelte";
  import { Loading, createBrowseState } from "@veelume/ui";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import FloorStage from "$lib/components/maps/FloorStage.svelte";
  import MapPane from "$lib/components/maps/MapPane.svelte";
  import { KINDS, LOOK } from "$lib/maps/look";
  import { finds, mainFloor, spotsOf, storeys, tabName } from "$lib/maps/model";
  import type { Box } from "$lib/maps/view";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { loadMap, loadMapSites, mapStore } from "$lib/state/maps.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    in: { kind: "one", default: "", narrows: false },
    at: { kind: "one", default: "", narrows: false },
    floor: { kind: "one", default: "", narrows: false },
    type: { kind: "one", default: "", narrows: false },
    sel: { kind: "one", default: "", narrows: false },
  });
  const v = $derived(browse.values);

  let ready = $state(false);
  onMount(async () => {
    await Promise.all([ensureChannel(), loadMapSites()]);
    ready = true;
  });

  const channel = $derived(dataStore.channel);
  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");

  // ── Places ────────────────────────────────────────────────────────────────
  const sites = $derived(mapStore.sites);
  const site = $derived(sites.find((s) => s.id === v.at) ?? null);
  const systems = $derived([...new Set(["Stanton", ...sites.map((s) => s.system)])]);
  const system = $derived(site?.system ?? (v.in || systems[0]));
  /** A search looks in every system. */
  const listed = $derived(
    v.q.trim() ? sites.filter((s) => finds(v.q, s.name, s.part, s.group, s.system, s.near)) : sites.filter((s) => s.system === system),
  );
  const beside = $derived(site ? sites.filter((s) => s.group === site.group) : []);

  const cleared = { q: "", floor: "", type: "", sel: "" };
  const open = (id: string) => browse.setMany({ ...cleared, at: id, in: "" });
  const leave = (to = system) => browse.setMany({ ...cleared, at: "", in: to });

  // The statuses count too: a new build under the same channel is a new map.
  $effect(() => {
    void dataStore.statuses;
    const [c, id] = [channel, site?.id];
    if (c && id) untrack(() => void loadMap(c, id));
  });

  // ── The opened place ──────────────────────────────────────────────────────
  const map = $derived(site ? mapStore.map(site.id) : undefined);
  const floors = $derived(map ? storeys(map) : []);
  const spots = $derived(map ? spotsOf(map) : []);
  const floor = $derived.by(() => {
    const i = Number(v.floor);
    return map ? (v.floor !== "" && map.floors[i] ? i : mainFloor(map)) : 0;
  });
  const types = $derived(KINDS.map((k) => ({ kind: k, n: spots.filter((s) => s.kind === k).length })).filter((t) => t.n));
  const rows = $derived(
    spots.filter((s) => (v.type ? s.kind === v.type : !s.quiet || s.id === v.sel) && (!v.q.trim() || finds(v.q, s.name, LOOK[s.kind].many))),
  );
  /** With one kind on, how many of it a floor has. */
  const onFloor = $derived(v.type || v.q.trim() ? new Map([...Map.groupBy(rows, (s) => s.floor)].map(([k, l]) => [k, l.length])) : null);

  function pick(id: string) {
    const s = spots.find((x) => x.id === id);
    if (!s) return;
    if (v.sel === id) browse.set("sel", "");
    else browse.setMany({ sel: id, floor: String(s.floor) });
  }
  const goFloor = (i: number) => browse.setMany({ floor: String(i), sel: "" });
  /** One kind alone, on a floor that has it. */
  function only(kind: string) {
    if (v.type === kind) return browse.set("type", "");
    const of = spots.filter((s) => s.kind === kind);
    const there = of.some((s) => s.floor === floor) || !of.length ? floor : of[0].floor;
    browse.setMany({ type: kind, floor: String(there), sel: "" });
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !v.sel) return;
    if ((e.target as HTMLElement | null)?.closest("input, [role=menu]")) return;
    browse.set("sel", "");
  }

  const many = $derived(floors.length > 1);
  const PANE = 344;
  const FLOORS = 150;
  const inset = $derived<Box>([many ? FLOORS : 0, 0, PANE, 0]);
  const blocked = $derived([
    (w: number, h: number): Box => [w - PANE, 0, w, h],
    (_: number, h: number): Box => [many ? FLOORS : 0, h - 48, 460, h],
    ...(many ? [(_: number, h: number): Box => [0, 0, FLOORS, Math.min(h, 24 + floors.length * 32)]] : []),
  ]);
  const error = $derived(site ? mapStore.error(site.id) : null);
</script>

<svelte:window {onkeydown} />

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <header class="tabs">
      <h1>Map</h1>
      <nav aria-label="Star system">
        {#each systems as s (s)}
          <button type="button" class="tab" class:active={s === system} aria-pressed={s === system} onclick={() => leave(s)}>{s}</button>
        {/each}
      </nav>
      <span class="grow"></span>
      {#if channel}<span class="build">{channel.toUpperCase()} {release}</span>{/if}
    </header>

    <div class="line">
      <input
        class="input"
        type="search"
        value={v.q}
        oninput={(e) => browse.set("q", e.currentTarget.value)}
        placeholder={site ? "Card, fuse, door or terminal" : "Place, moon or system"}
        aria-label={site ? "Search this place" : "Search places"}
      />
      {#if beside.length > 1}
        <nav class="tabs beside" aria-label={site?.group}>
          {#each beside as s (s.id)}
            <button type="button" class="tab" class:active={s === site} aria-pressed={s === site} onclick={() => open(s.id)}>{tabName(s, beside)}</button>
          {/each}
        </nav>
      {/if}
    </div>

    {#if site}
      <div class="types" role="group" aria-label="Show one kind">
        {#each types as t (t.kind)}
          <button
            type="button"
            class="chip"
            class:on={v.type === t.kind}
            aria-pressed={v.type === t.kind}
            style="--hue: var({LOOK[t.kind].hue})"
            onclick={() => only(t.kind)}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LOOK[t.kind].icon} /></svg>{LOOK[t.kind].many}<span>{t.n}</span>
          </button>
        {/each}
      </div>
    {/if}

    <div class="frame">
      {#if map}
        <FloorStage {map} {floor} {spots} sel={v.sel} type={v.type} {inset} {blocked} onpick={pick}>
          {#if many}
            <div class="floors" data-panel role="group" aria-label="Floor">
              {#each floors as f, i (f.index)}
                {#if f.part && f.part !== floors[i - 1]?.part}<h3>Area {f.part + 1}</h3>{/if}
                <button type="button" aria-pressed={f.index === floor} onclick={() => goFloor(f.index)}>
                  {f.name}{#if onFloor?.get(f.index)}<span>{onFloor.get(f.index)}</span>{/if}
                </button>
              {/each}
            </div>
          {/if}
        </FloorStage>
      {:else}
        <div class="empty">
          {#if error}
            <p class="error">{error}</p>
            <button type="button" class="btn" onclick={() => channel && site && loadMap(channel, site.id)}>Try again</button>
          {:else if site}
            <Loading label="Drawing the map" detail="It is made from your game files once per patch, in a few seconds." />
          {:else if ready}
            <p>Pick a place to see its floors.</p>
          {/if}
        </div>
      {/if}
      <MapPane sites={listed} {site} {map} {floors} {floor} spots={rows} sel={v.sel} onopen={open} onback={() => leave()} onpick={pick} />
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
  header.tabs {
    align-items: baseline;
    gap: 12px;
    margin-bottom: 0;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.6rem;
    font-weight: var(--weight-bold);
    color: var(--text-strong);
  }
  nav {
    display: flex;
    gap: 2px;
  }
  .grow {
    flex: 1;
  }
  .build {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-faint);
  }

  /* As high as with the tabs beside it, so opening a place moves nothing. */
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
  }
  .line .input {
    flex: none;
    width: 280px;
  }
  .beside {
    min-width: 0;
    margin: 0;
    border-bottom: 0;
    overflow-x: auto;
  }
  .beside .tab {
    margin: 0;
    white-space: nowrap;
  }

  .types {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    min-height: 30px;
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
  .chip svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: color-mix(in srgb, var(--hue) 85%, var(--text));
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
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
  .chip.on {
    border-color: var(--accent-border);
    background: var(--accent-fill-weak);
    color: var(--text-strong);
  }

  .frame {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-sunk);
  }
  .empty {
    display: grid;
    place-content: center;
    justify-items: center;
    height: 100%;
    margin-right: 344px;
    color: var(--text-dim);
  }

  /* Top floor first, as they lie above each other. */
  .floors {
    position: absolute;
    left: 12px;
    top: 12px;
    display: flex;
    flex-direction: column;
    width: 130px;
    max-height: calc(100% - 76px);
    box-sizing: border-box;
    padding: 3px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    cursor: auto;
  }
  .floors h3 {
    margin: 0;
    padding: 9px 9px 3px;
    font-family: var(--font-body);
    font-size: 0.72rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-faint);
  }
  .floors button {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    height: 30px;
    padding: 0 9px;
    border-radius: var(--radius);
    font-size: 0.82rem;
    font-variant-numeric: tabular-nums;
    color: var(--text-dim);
    cursor: pointer;
  }
  .floors button:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
  }
  .floors button[aria-pressed="true"] {
    background: var(--accent-fill);
    color: var(--text-strong);
  }
  .floors button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .floors button span {
    font-family: var(--font-mono);
    font-size: 0.72rem;
    color: var(--text);
  }
</style>
