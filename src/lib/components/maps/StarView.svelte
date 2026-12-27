<script lang="ts">
  // The star map (UX board "Map"): the search on top, the map with its
  // legend, and the panel that says where one is. Each layer is one of the
  // app's modules; one that is off or has nothing to show is not in the legend.
  import { onMount } from "svelte";
  import { storedValue } from "@veelume/ui";
  import type { MapSiteView, OutpostKind, Service } from "$lib/bindings";
  import { finds } from "$lib/maps/model";
  import { marksOf } from "$lib/maps/outside/model";
  import { isMoon, moonsOf, outpostsOf, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { glyphOf } from "$lib/maps/star/glyphs";
  import { LAYER, legsIn, type LayerId, type Mark } from "$lib/maps/star/layers";
  import { choose, focusOf, groupOf, home, intoOf, listOf, pickOnMap, standsOn, upFrom, type At } from "$lib/maps/star/nav";
  import { panelOf, search, tipOf, whereabouts, type Fact, type Find } from "$lib/maps/star/panel";
  import { SERVICES, offerOf, service } from "$lib/maps/star/services";
  import type { MapUrl } from "$lib/maps/url";
  import { layerStore, loadLayers, locateLayers, oreAt, servicesAt } from "$lib/state/mapLayers.svelte";
  import { loadLand, loadOutside, loadRelief, loadServices, mapStore, watchServices } from "$lib/state/maps.svelte";
  import { miningUi } from "$lib/state/mining.svelte";
  import { watchPlans } from "$lib/state/plans.svelte";
  import Glyph from "./Glyph.svelte";
  import LayerLegend from "./LayerLegend.svelte";
  import OutsideView from "./OutsideView.svelte";
  import PlacePane from "./PlacePane.svelte";
  import StarPane from "./StarPane.svelte";
  import StarStage from "./StarStage.svelte";

  let {
    url,
    channel,
    atlas,
    system,
    onopen,
  }: {
    url: MapUrl;
    channel: string;
    atlas: Atlas;
    system: string;
    /** Open a place's floor plan. */
    onopen: (site: MapSiteView) => void;
  } = $props();

  onMount(() => watchPlans(() => channel));
  onMount(() => watchServices(() => channel));
  $effect(() => void loadServices(channel));
  $effect(() => void loadLayers(channel));
  $effect(() => locateLayers());

  // ── Where one is ──────────────────────────────────────────────────────────
  // Each part on its own first: typing a search must not make it a new place.
  const v = $derived(url.values);
  const sel = $derived(atlas.nodes.has(v.place) ? v.place : "");
  const globe = $derived(v.deep !== "");
  const list = $derived(v.list);
  const together = $derived(v.group);
  const what = $derived(v.for);
  const kind = $derived(v.kind as OutpostKind | "");
  /** The same one while its places are looked through: the view stays then. */
  const group = $derived.by<At["group"]>(() => {
    return groupOf(together.split(",").flatMap((id) => atlas.nodes.get(id) ?? []), what);
  });
  const at = $derived<At>({ system, sel, globe, list, group });
  /** `out`: right on to around the place, in the same step: the address is
   *  the old one until it has changed, a second change would start from it. */
  function go(to: At, out = false) {
    const same = listOf(atlas, to, !!trip) === listOf(atlas, at, !!trip);
    url.setMany({
      q: "",
      in: to.system,
      place: to.sel,
      deep: to.globe ? "1" : "",
      list: to.list,
      group: to.group?.nodes.map((n) => n.id).join(",") ?? "",
      for: to.group?.what ?? "",
      kind: same ? kind : "",
      out: out ? "1" : "",
      sel: "",
    });
  }
  /** The place one is around, in 3D over the map. */
  const outside = $derived.by(() => {
    const n = v.out ? atlas.nodes.get(sel) : undefined;
    return n && intoOf(n) === "outside" ? n : null;
  });
  /** Those on the ground are looked at right on the globe, the others by
   *  themselves. */
  const inside = $derived(outside && standsOn(outside, mapStore.relief, mapStore.floats) ? outside : null);
  const spots = (id: string) => {
    const o = mapStore.outside(id);
    return o ? marksOf(o.spots, mapStore.sites) : [];
  };
  const insideMarks = $derived(inside ? spots(inside.id) : []);
  // A place picked on its globe is most likely where one goes next.
  $effect(() => {
    const n = globe && !outside ? atlas.nodes.get(sel) : undefined;
    if (!n || intoOf(n) !== "outside" || !standsOn(n, mapStore.relief, mapStore.floats)) return;
    const t = setTimeout(() => void loadOutside(channel, n.id), 400);
    return () => clearTimeout(t);
  });
  let pointed = $state("");
  /** Looked at one after the other. */
  let turn = 0;
  function showSpot(row: string) {
    const of = insideMarks.filter((m) => m.row === row);
    turn = row === v.sel ? turn + 1 : 0;
    if (row !== v.sel) url.set("sel", row);
    stage?.goTo(of[turn % of.length]);
  }
  const leave = () => url.setMany({ out: "", sel: "" });
  /** Go inside a place, as far as the app knows it. */
  function into(n: Node) {
    const site = mapStore.sites.find((s) => n.maps.includes(s.id));
    if (intoOf(n) === "outside") {
      go(n.id === sel ? at : pickOnMap(atlas, at, n, !!trip), true);
    } else if (site) onopen(site);
  }
  /** On the map a station opens at once; other places once they are picked:
   *  a planet has a hundred of them to look through. */
  function onmap(n: Node) {
    if ((intoOf(n) === "outside" && n.kind !== "outpost") || (n.id === sel && intoOf(n))) into(n);
    else go(pickOnMap(atlas, at, n, !!trip));
  }
  const pick = (n: Node, from: string | null) => go(choose(atlas, at, n, from));

  // ── Layers ────────────────────────────────────────────────────────────────
  const shown = storedValue<LayerId[]>(
    "starlume.map.layers",
    ["trip"],
    (x): x is LayerId[] => Array.isArray(x) && x.every((l) => typeof l === "string" && l in LAYER),
  );
  const on = (id: LayerId) => shown.value.includes(id);
  function toggle(id: LayerId) {
    shown.value = on(id) ? shown.value.filter((l) => l !== id) : [...shown.value, id];
  }

  const ore = $derived(
    layerStore.ores.find((o) => o.id === miningUi.ore) ?? layerStore.ores.find((o) => o.name === "Laranite") ?? layerStore.ores[0] ?? null,
  );
  const chosen = storedValue<Service[]>("starlume.map.services", ["refinery"], (x): x is Service[] => Array.isArray(x) && x.every((s) => SERVICES.includes(s)));
  const services = $derived(SERVICES.filter((s) => layerStore.served.has(s)));
  const picked = $derived(services.filter((s) => chosen.value.includes(s)));
  /** The ones the map marks. */
  const lit = $derived(on("service") ? picked : []);
  const oreShares = $derived(ore ? oreAt(ore.id) : new Map<string, number>());
  const layers = $derived(
    [
      { id: "trip" as const, name: "Your trip", has: !!layerStore.trip },
      { id: "items" as const, name: "Your items", has: layerStore.held.size > 0 },
      { id: "service" as const, name: "Services", has: services.length > 0 },
      { id: "ore" as const, name: "Ore", has: !!ore },
    ].filter((l) => l.has),
  );
  /** Picking one is asking to see it. */
  function showServices(of: Service[]) {
    chosen.value = of;
    if (on("service") !== of.length > 0) toggle("service");
  }
  function showOre(id: string) {
    miningUi.ore = id;
    if (!on("ore")) toggle("ore");
  }
  let legend = $state(0);
  const trip = $derived(on("trip") ? layerStore.trip : null);
  const marks = $derived.by(() => {
    const out = new Map<string, Mark[]>();
    const add = (id: string, m: Mark) => out.set(id, [...(out.get(id) ?? []), m]);
    trip?.stops.forEach((s, i) => s.node && add(s.node.id, { layer: "trip", stop: i + 1 }));
    if (on("items")) for (const [id, h] of layerStore.held) add(id, { layer: "items", count: h.items + h.ships });
    for (const s of lit) for (const n of layerStore.served.get(s) ?? []) add(n.id, { layer: "service", icon: service(s).icon });
    if (on("ore")) for (const [id, share] of oreShares) add(id, { layer: "ore", share });
    if (group?.what) for (const n of group.nodes) add(n.id, { layer: "loot" });
    return out;
  });
  const legs = $derived(trip ? legsIn(atlas, system, trip.stops.map((s) => s.node)) : []);

  const many = (n: number, one: string) => `${n.toLocaleString("en-US")} ${one}${n === 1 ? "" : "s"}`;
  const heldText = (h: { items: number; ships: number }) => [h.items && many(h.items, "item"), h.ships && many(h.ships, "ship")].filter(Boolean).join(" and ");
  /** What the panel lists of the layers that are on; a trip has its own list. */
  const shows = $derived<Find[]>([
    ...lit.map((s) => ({ id: s, layer: "service" as const, name: service(s).name, icon: service(s).icon, at: new Map((layerStore.served.get(s) ?? []).map((n) => [n.id, ""])) })),
    ...(on("items") && layerStore.held.size ? [{ id: "items", layer: "items" as const, name: "Your items", at: new Map([...layerStore.held].map(([id, h]) => [id, heldText(h)])) }] : []),
    ...(on("ore") && ore ? [{ id: "ore", layer: "ore" as const, name: ore.name, at: new Map([...oreShares].map(([id, x]) => [id, `${Math.round(x * 100)}%`])) }] : []),
  ]);
  function facts(n: Node): Fact[] {
    const out: Fact[] = [];
    trip?.stops.forEach((s, i) => s.node === n && out.push({ layer: "trip", name: s.what, small: `Stop ${i + 1} of your trip`, value: "" }));
    const held = layerStore.held.get(n.id);
    if (held) out.push({ layer: "items", name: `${heldText(held)} of yours`, small: "My Items", value: "" });
    const share = oreShares.get(n.id);
    if (ore && share) out.push({ layer: "ore", name: ore.name, small: "Rock finder", value: `${Math.round(share * 100)}%` });
    return out;
  }

  /** On hover: of the places a planet stands for only what the map shows. */
  const tip = (n: Node, title: string, of: Node[]) => {
    const more = (x: Node): Fact[] => {
      const all = facts(x).filter((f) => x === n || on(f.layer));
      if (x !== n) for (const s of lit) if (servicesAt(x).includes(s)) all.push({ layer: "service", name: service(s).name, small: "", value: "" });
      if (x.maps.length && x === n) all.push({ layer: "floors", name: "Floor map", small: "", value: x.maps.length > 1 ? String(x.maps.length) : "" });
      if (group?.what && group.nodes.includes(x)) all.push({ layer: "loot", name: group.what, small: "", value: "" });
      return all;
    };
    return tipOf(atlas, n, title, of, more, servicesAt);
  };

  // ── The panel and the search ──────────────────────────────────────────────
  const panel = $derived(panelOf({ atlas, at, here: mapStore.here, trip, kind, finds: shows, services: servicesAt }));
  let stage = $state<StarStage>();
  /** One kind alone; the globe turns to where most of it is. */
  function only(k: OutpostKind) {
    const off = kind === k;
    url.set("kind", off ? "" : k);
    if (!off && panel.body) stage?.turnToMost(outpostsOf(atlas.systems.get(system)!, panel.body).flatMap((n) => (n.outpost === k && n.off ? [n.off] : [])));
  }
  /** From a planet's surface to the next one's. */
  function hop(n: Node) {
    const down = !isMoon(n) && !!focusOf(atlas, at)?.globe && moonsOf(atlas.systems.get(system)!, n).length > 0;
    go({ system, sel: n.id, globe: down, list: "", group: null });
  }

  const hits = $derived(search(atlas, v.q));
  const siteHits = $derived(v.q.trim().length < 2 ? [] : mapStore.sites.filter((s) => finds(v.q, s.name, s.part, s.group, s.near)).slice(0, 4));
  let looking = $state(false);
  let find = $state<HTMLDivElement>();
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || (e.target as HTMLElement | null)?.closest("input, [role=menu], [role=listbox]")) return;
    if (outside) leave();
    else if (at.sel || at.group) go(upFrom(atlas, at));
  }
  function onfind(e: KeyboardEvent) {
    if (e.key === "Escape") url.set("q", "");
    if (e.key !== "Enter") return;
    if (hits[0]) pick(hits[0], null);
    else if (siteHits[0]) onopen(siteHits[0]);
  }
</script>

<svelte:window {onkeydown} />

<div class="line">
  <div class="find" bind:this={find} onfocusin={() => (looking = true)} onfocusout={(e) => (looking = !!find?.contains(e.relatedTarget as HTMLElement | null))}>
    <input
      class="input"
      type="search"
      value={v.q}
      oninput={(e) => url.set("q", e.currentTarget.value)}
      onkeydown={onfind}
      placeholder="Planet, station or outpost"
      aria-label="Search places"
    />
    {#if looking && v.q.trim().length > 1}
      <div class="hits">
        {#each hits as n (n.id)}
          <button type="button" onclick={() => pick(n, null)}>
            <Glyph id={glyphOf(n)} hue={n.hue} /><span>{n.name}<small>{whereabouts(atlas, n)}</small></span>
          </button>
        {/each}
        {#if siteHits.length}
          <h3>Floor maps</h3>
          {#each siteHits as s (s.id)}
            <button type="button" onclick={() => onopen(s)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER.floors.icon} /></svg><span>{s.name}<small>{s.part ?? s.near}</small></span>
            </button>
          {/each}
        {/if}
        {#if !hits.length && !siteHits.length}<p>Nothing matches.</p>{/if}
      </div>
    {/if}
  </div>
</div>

<div class="frame">
  <StarStage bind:this={stage} {atlas} {at} {kind} {marks} {legs} {lit} covered={344} corner={layers.length ? [184, legend + 24] : [0, 0]} {tip} resting={!!outside && !inside} relief={mapStore.relief} onglobe={(id) => loadRelief(channel, id)} land={mapStore.land} floats={mapStore.floats} outside={mapStore.outside} trouble={!!mapStore.outsideError} {spots} {inside} spot={v.sel} {pointed} onland={(body, spot) => loadLand(channel, body, spot)} onplace={(id) => loadOutside(channel, id)} onspot={(row) => url.set("sel", row)} {onopen} onaway={leave} onpick={onmap} onenter={(n) => go({ ...home(system), sel: n.id })} oninto={into} ondown={go} onup={() => go(upFrom(atlas, at))}>
    {#if layers.length}
      <LayerLegend {layers} shown={shown.value} ores={layerStore.ores} ore={ore?.id ?? ""} {services} {picked} bind:height={legend} ontoggle={toggle} onore={showOre} onservices={showServices} />
    {/if}
    <!-- Hidden, not gone: it is still scrolled to the same row afterwards. -->
    <div class:beneath={inside}>
      <StarPane
        {atlas}
        {panel}
        stops={trip?.stops ?? []}
        {sel}
        here={mapStore.here}
        {kind}
        {facts}
        offer={(n) => offerOf(servicesAt(n), mapStore.about(n))}
        {lit}
        onpick={(n) => pick(n, panel.key)}
        onfind={(n) => pick(n, null)}
        ongo={go}
        onhop={hop}
        onkind={only}
        oninto={into}
        onsurface={() => panel.body && go({ system, sel: panel.body.id, globe: true, list: "", group: null })}
      />
    </div>
  </StarStage>
  {#if inside}
    {#if mapStore.outsideError}
      <div class="state">
        <p class="error">{mapStore.outsideError}</p>
        <button type="button" class="btn" onclick={() => loadOutside(channel, inside.id)}>Try again</button>
      </div>
    {/if}
    {#key inside.id}
      <PlacePane
        {atlas}
        node={inside}
        marks={insideMarks}
        about={{ facts: facts(inside), offer: offerOf(servicesAt(inside), mapStore.about(inside)), lit }}
        here={mapStore.here}
        sel={v.sel}
        bind:over={pointed}
        onshow={showSpot}
        ongo={go}
        onpick={(n) => pick(n, null)}
        {onopen}
      />
    {/key}
  {:else if outside}
    {#key outside.id}
      <OutsideView
        {url}
        {channel}
        {atlas}
        node={outside}
        about={{ facts: facts(outside), offer: offerOf(servicesAt(outside), mapStore.about(outside)), lit }}
        here={mapStore.here}
        onleave={leave}
        ongo={go}
        onpick={(n) => pick(n, null)}
        {onopen}
      />
    {/key}
  {/if}
</div>

<style>
  .beneath {
    visibility: hidden;
  }
  /* Over the picture: it takes no room, so nothing moves when it goes. */
  .state {
    position: absolute;
    left: 0;
    right: 344px;
    top: 18px;
    z-index: 8;
    display: grid;
    justify-items: center;
    gap: 6px;
    color: var(--text-dim);
    pointer-events: none;
  }
  .state button {
    pointer-events: auto;
  }
  .find {
    position: relative;
    z-index: 12;
  }
  .hits {
    position: absolute;
    left: 0;
    top: calc(100% + 4px);
    width: 400px;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    box-shadow: var(--shadow-panel);
  }
  .hits button {
    all: unset;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 32px;
    padding: 5px 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text);
    cursor: pointer;
  }
  .hits button:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .hits button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .hits small {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .hits h3 {
    margin: 8px 8px 2px;
    font-family: var(--font-body);
    font-size: 0.75rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-dim);
  }
  .hits p {
    margin: 0;
    padding: 8px;
    font-size: 0.84rem;
    color: var(--text-dim);
  }
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    fill: none;
    stroke: color-mix(in srgb, var(--hue-sky) 70%, var(--text));
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
