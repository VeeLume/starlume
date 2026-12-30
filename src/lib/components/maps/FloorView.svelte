<script lang="ts">
  // The floor plans of a place (UX board "Map"): its floors lie above each
  // other on the left, and the buttons on top leave one kind of thing on the
  // plan.
  import { untrack } from "svelte";
  import { SearchField, pageSearch, Button, Loading } from "@veelume/ui";
  import type { MapSiteView } from "$lib/bindings";
  import { KINDS, LOOK } from "$lib/maps/look";
  import { finds, mainFloor, spotsOf, storeys } from "$lib/maps/model";
  import type { MapUrl } from "$lib/maps/url";
  import type { Box } from "$lib/maps/view";
  import { dataStore } from "$lib/state/data.svelte";
  import { loadMap, mapStore } from "$lib/state/maps.svelte";
  import BarLead from "$lib/components/BarLead.svelte";
  import FloorPane from "./FloorPane.svelte";
  import FloorStage from "./FloorStage.svelte";
  import MapChip from "./MapChip.svelte";

  let {
    url,
    channel,
    site,
    from,
    onopen,
  }: {
    url: MapUrl;
    channel: string;
    site: MapSiteView;
    /** Where on the star map it is, to go back to. */
    from: { name: string; go: () => void };
    onopen: (site: MapSiteView) => void;
  } = $props();

  const v = $derived(url.values);
  const parts = $derived(mapStore.sites.filter((s) => s.name === site.name && s.system === site.system));

  // The statuses count too: a new build under the same channel is a new map.
  $effect(() => {
    void dataStore.statuses;
    const [c, id] = [channel, site.id];
    untrack(() => void loadMap(c, id));
  });

  // ── The opened place ──────────────────────────────────────────────────────
  const map = $derived(mapStore.map(site.id));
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
    if (v.sel === id) url.set("sel", "");
    else url.setMany({ sel: id, floor: String(s.floor) });
  }
  const goFloor = (i: number) => url.setMany({ floor: String(i), sel: "" });
  /** One kind alone, on a floor that has it. */
  function only(kind: string) {
    if (v.type === kind) return url.set("type", "");
    const of = spots.filter((s) => s.kind === kind);
    const there = of.some((s) => s.floor === floor) || !of.length ? floor : of[0].floor;
    url.setMany({ type: kind, floor: String(there), sel: "" });
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !v.sel) return;
    if ((e.target as HTMLElement | null)?.closest("input, [role=menu]")) return;
    url.set("sel", "");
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
  const error = $derived(mapStore.error(site.id));
</script>

<svelte:window {onkeydown} />

<BarLead>
  <SearchField
    {@attach pageSearch}
    class="w-70 flex-none"
    value={v.q}
    onsearch={(q) => url.set("q", q)}
    placeholder="Card, fuse, door or terminal"
    label="Search this place"
  />
</BarLead>

<div class="chips" role="group" aria-label="Show one kind">
  {#each types as t (t.kind)}
    <MapChip icon={LOOK[t.kind].icon} hue={LOOK[t.kind].hue} name={LOOK[t.kind].many} n={t.n} on={v.type === t.kind} onclick={() => only(t.kind)} />
  {/each}
</div>

<div class="frame">
  {#if map}
    <FloorStage {map} {floor} {spots} sel={v.sel} type={v.type} {inset} {blocked} onpick={pick} onup={from.go}>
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
        <Button variant="secondary" onclick={() => loadMap(channel, site.id)}>Try again</Button>
      {:else}
        <Loading label="Drawing the map" detail="It is made from your game files once per patch, in a few seconds." />
      {/if}
    </div>
  {/if}
  <FloorPane {site} {parts} {map} {floors} {floor} spots={rows} sel={v.sel} up={from.name} onback={from.go} onpick={pick} {onopen} />
</div>

<style>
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
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .floors button span {
    font-family: var(--font-mono);
    font-size: 0.72rem;
    color: var(--text);
  }
</style>
