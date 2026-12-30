<script lang="ts">
  // The star map (UX board "Map"): the search on top, the map with its
  // legend, and the panel that says where one is. Each layer is one of the
  // app's modules; one that is off or has nothing to show is not in the legend.
  import { onMount, untrack } from "svelte";
  import { SearchField, pageSearch, Button, storedValue } from "@veelume/ui";
  import type { MapSiteView, OutpostKind, Service } from "$lib/bindings";
  import BarLead from "$lib/components/BarLead.svelte";
  import { finds } from "$lib/maps/model";
  import { marksOf } from "$lib/maps/outside/model";
  import { isMoon, moonsOf, outpostsOf, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { glyphOf } from "$lib/maps/star/glyphs";
  import { LAYER, legsIn, type LayerId, type Mark } from "$lib/maps/star/layers";
  import { choose, focusOf, groupOf, home, intoOf, listOf, pickOnMap, standsOn, upFrom, type At } from "$lib/maps/star/nav";
  import { panelOf, search, tipOf, whereabouts, type Fact, type Find } from "$lib/maps/star/panel";
  import { SERVICES, offerOf, padsOf, service } from "$lib/maps/star/services";
  import type { MapUrl } from "$lib/maps/url";
  import { trailOf, waysOf, type Flight } from "$lib/maps/star/flight";
  import { len, sub, type Vec } from "$lib/maps/star/vec";
  import { isLow, pumps, tankOf } from "$lib/maps/star/refuel";
  import { followAt, sameAt, strays, voyageOf } from "$lib/maps/star/voyage";
  import { around, awayFrom, glowsOf, hueOf, nextStops, sorted, type Off, type Why } from "$lib/maps/star/yours";
  import { flyTo, loadTrail, navStore, shipIsAt, watchNav } from "$lib/state/nav.svelte";
  import { layerStore, loadLayers, locateLayers, oreAt, servicesAt } from "$lib/state/mapLayers.svelte";
  import { loadLand, loadOutside, loadRelief, loadServices, mapStore, watchServices } from "$lib/state/maps.svelte";
  import { miningUi } from "$lib/state/mining.svelte";
  import { watchPlans } from "$lib/state/plans.svelte";
  import { watchSession } from "$lib/state/session.svelte";
  import { plansStore } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import FlightCard from "./FlightCard.svelte";
  import Glyph from "./Glyph.svelte";
  import LayerLegend from "./LayerLegend.svelte";
  import OutsideView from "./OutsideView.svelte";
  import PlacePane from "./PlacePane.svelte";
  import StarPane from "./StarPane.svelte";
  import StarStage from "./StarStage.svelte";
  import VoyageStrip from "./VoyageStrip.svelte";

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
  // The settings can come after the page.
  const logs = $derived(settingsStore.current?.enabled_modules.includes("session") ?? false);
  $effect(() => (logs ? watchSession() : undefined));
  $effect(() => void loadServices(channel));
  $effect(() => void loadLayers(channel));
  $effect(() => locateLayers());
  onMount(watchNav);
  /** Where there is day: a planet turns by a degree or two a minute. */
  let now = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 15_000);
    return () => clearInterval(timer);
  });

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
    "starlume.map.show",
    ["you"],
    (x): x is LayerId[] => Array.isArray(x) && x.every((l) => typeof l === "string" && l in LAYER),
  );
  /** Turned off while it was there by itself: not again for this low tank. */
  let hushed = $state(false);
  const on = (id: LayerId) => shown.value.includes(id) || (id === "refuel" && low && !hushed);
  function toggle(id: LayerId) {
    if (id === "refuel") hushed = on(id);
    if (id === "refuel" && hushed && !shown.value.includes(id)) return;
    shown.value = shown.value.includes(id) ? shown.value.filter((l) => l !== id) : [...shown.value, id];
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
      { id: "you" as const, name: "For you", has: layerStore.yours.length > 0 },
      { id: "trip" as const, name: "Your trip", has: !!layerStore.trip },
      { id: "service" as const, name: "Services", has: services.length > 0 },
      { id: "refuel" as const, name: "Refuel", has: !!settingsStore.current?.telemetry_enabled && layerStore.served.has("refuel") },
      { id: "ore" as const, name: "Ore", has: !!ore },
      { id: "trail" as const, name: "Your travels", has: !!settingsStore.current?.gamelog_enabled && settingsStore.current.enabled_modules.includes("session") },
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
    for (const s of lit) for (const n of layerStore.served.get(s) ?? []) add(n.id, { layer: "service", icon: service(s).icon });
    if (on("ore")) for (const [id, share] of oreShares) add(id, { layer: "ore", share });
    if (group?.what) for (const n of group.nodes) add(n.id, { layer: "loot" });
    return out;
  });
  // ── Where you were ────────────────────────────────────────────────────────
  const since = storedValue<number>("starlume.map.trail", 0, (x): x is number => typeof x === "number" && x >= 0);
  $effect(() => {
    if (!on("trail")) return;
    // Again once a flight has ended.
    void navStore.ended;
    void loadTrail(channel, since.value);
  });
  const trail = $derived(on("trail") && navStore.trail ? trailOf(atlas, navStore.trail.sessions) : []);
  /** When you came to each place. */
  const been = $derived.by(() => {
    const out = new Map<string, number[]>();
    for (const stay of trail.flat()) out.set(stay.node.id, [...(out.get(stay.node.id) ?? []), stay.at]);
    return out;
  });
  const often = $derived(new Map([...been].map(([id, times]) => [id, times.length])));
  const went = $derived(waysOf(trail, (a, b) => legsIn(atlas, system, [a, b])));
  const day = (ms: number) => new Date(ms).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

  // ── Your ship ─────────────────────────────────────────────────────────────
  function flying(body: string): Flight | null {
    const { here, track, target } = navStore;
    const past = on("trail") ? (navStore.trail?.flown ?? []).filter((f) => f.body === body).map((f) => f.points as Vec[]) : [];
    const ours = here?.body === body ? { at: here.at as Vec, heading: here.landed ? null : here.heading, sure: here.sure } : null;
    const goal = target?.body === body ? (target.at as Vec) : null;
    return ours || goal || past.length ? { here: ours, track: ours ? track : [], target: goal, past } : null;
  }
  const flyThere = (n: Node) => void flyTo({ body: n.up!, at: n.off!.map((x) => x * 1e9) as Vec, place: n.id, name: n.name });
  const spotOn = (body: string) => `Spot on ${atlas.nodes.get(body)?.name ?? "the ground"}`;
  const targetName = $derived(navStore.target?.name ?? null);
  /** To the ship, or to its target while there is none. */
  function showFlight() {
    const to = navStore.here ?? navStore.target;
    const body = to && atlas.nodes.get(to.body);
    if (!to || !body) return;
    if (inside) leave();
    if (body.system === system && focusOf(atlas, at)?.globe && focusOf(atlas, at)?.body.id === body.id) stage?.lookAt(body, to.at as Vec);
    else go({ ...home(body.system), sel: body.id, globe: true });
  }
  // ── The map stays on it ───────────────────────────────────────────────────
  const voyage = $derived(voyageOf(atlas, navStore.space, mapStore.here, navStore.course));
  const lead = $derived(voyage && followAt(voyage, (navStore.here && atlas.nodes.get(navStore.here.body)) || null));
  const leadKey = $derived(lead ? `${lead.system}|${lead.sel}|${lead.globe}` : "");
  /** Unless the map was opened for something else. */
  let follow = $state(untrack(() => !(v.in || v.place || v.group || v.q) || (!!lead && sameAt(at, lead))));
  /** Where it led to last, and whether the page has got there. */
  let led: { to: At; there: boolean } | null = null;
  $effect(() => {
    const to = follow && leadKey ? untrack(() => lead) : null;
    untrack(() => {
      led = to && { to, there: sameAt(at, to) };
      if (led && !led.there) go(led.to);
    });
  });
  $effect(() => {
    const now = at;
    untrack(() => {
      if (!led) return;
      if (sameAt(now, led.to)) led.there = true;
      else if (led.there && strays(atlas, led.to, now)) follow = false;
    });
  });
  const rides = $derived(follow && !!voyage?.jump && at.system === voyage.system && !at.group && !focusOf(atlas, at));
  $effect(() => {
    const { here } = navStore;
    const body = follow && here ? atlas.nodes.get(here.body) : undefined;
    if (!here || !body) return;
    const look = () => stage?.keepShip(body, here.at as Vec);
    if (untrack(() => look())) return;
    const t = setTimeout(look, 1100);
    return () => clearTimeout(t);
  });
  // A jump of over a minute is time to read about where it goes.
  const LONG = 60;
  let long = $state(false);
  let shut = $state(false);
  $effect(() => {
    if (!voyage?.jump) [long, shut] = [false, false];
    else if ((voyage.jump.arrival ?? 0) > LONG) long = true;
  });
  /** What the panel is about: where the ship goes, until one picks something. */
  const about = $derived<At>(rides && long && !shut && !at.sel && voyage?.jump?.goal ? { ...at, sel: voyage.jump.goal.id } : at);
  const goPanel = (to: At) => (about !== at && !to.sel && !to.group && to.system === system ? void (shut = true) : go(to));

  // ── What is there for you ─────────────────────────────────────────────────
  /** Where you are: your ship, or else the last place the log names. */
  const you = $derived(voyage ? voyage.node : mapStore.here);
  /** Where the ship is, or will be after its jump. */
  const from = $derived(voyage?.jump?.to ?? voyage?.node ?? mapStore.here);
  function away(n: Node): Off {
    if (voyage?.pos && !voyage.node && !voyage.jump) return n.system === voyage.system ? len(sub(n.pos, voyage.pos)) : undefined;
    return awayFrom(atlas, from, n);
  }
  const next = $derived(nextStops(atlas, layerStore.yours, away));
  const yours = $derived(on("you") ? sorted(layerStore.yours, away) : []);

  // ── Where to refuel ───────────────────────────────────────────────────────
  const tank = $derived(tankOf(voyage));
  const reached = $derived(pumps(layerStore.served.get("refuel") ?? [], (n) => mapStore.about(n)?.pads ?? [], navStore.pad, away, tank.range));
  const low = $derived(isLow(tank, reached) && layerStore.served.has("refuel") && !!(voyage?.jump ? voyage.jump.to : voyage?.node || voyage?.pos));
  $effect(() => {
    if (!low) hushed = false;
  });
  const refuel = $derived(on("refuel") ? { low, known: tank.range !== null, at: reached.map((p) => ({ ...p, pads: padsOf(mapStore.about(p.node)) })) } : null);

  const glows = $derived([
    ...[...glowsOf(yours)].map(([id, why]) => ({ id, hue: hueOf({ why }), strong: why !== "items" })),
    ...(refuel?.at ?? []).map((p) => ({ id: p.node.id, hue: LAYER.refuel.hue, strong: low })),
  ]);

  /** What a right click asks for, where it was. */
  let asked = $state.raw<{ body: Node; spot: Vec; place: Node | null; x: number; y: number } | null>(null);
  function answer(e: MouseEvent, what: "fly" | "here") {
    e.stopPropagation();
    if (!asked) return;
    const { body, spot, place } = asked;
    asked = null;
    if (what === "fly") void flyTo({ body: body.id, at: spot, place: place?.id ?? null, name: place?.name ?? spotOn(body.id) });
    else void shipIsAt(channel, body.id, spot);
  }
  const focusFirst = (node: HTMLElement) => node.querySelector("button")?.focus();

  const legs = $derived(trip ? legsIn(atlas, system, trip.stops.map((s) => s.node)) : []);

  /** What the panel lists of the layers that are on; a trip has its own list. */
  const shows = $derived<Find[]>([
    ...lit.map((s) => ({ id: s, layer: "service" as const, name: service(s).name, icon: service(s).icon, at: new Map((layerStore.served.get(s) ?? []).map((n) => [n.id, ""])) })),
    ...(on("ore") && ore ? [{ id: "ore", layer: "ore" as const, name: ore.name, at: new Map([...oreShares].map(([id, x]) => [id, `${Math.round(x * 100)}%`])) }] : []),
  ]);
  const YOURS: Why[] = ["contract", "plan", "items"];
  function facts(n: Node): Fact[] {
    const out: Fact[] = [];
    trip?.stops.forEach((s, i) => s.node === n && out.push({ layer: "trip", name: s.what, small: `Stop ${i + 1} of your trip`, value: "" }));
    for (const e of layerStore.yours) if (e.node === n) out.push({ layer: e.why, name: e.name, small: e.small, value: e.value });
    const share = oreShares.get(n.id);
    const times = been.get(n.id);
    if (times) out.push({ layer: "trail", name: "You were here", small: day(times.at(-1)!), value: times.length > 1 ? `${times.length} times` : "" });
    if (ore && share) out.push({ layer: "ore", name: ore.name, small: "Rock finder", value: `${Math.round(share * 100)}%` });
    return out;
  }

  /** On hover: of the places a planet stands for only what the map shows. */
  const tip = (n: Node, title: string, of: Node[]) => {
    const more = (x: Node): Fact[] => {
      const all = facts(x).filter((f) => x === n || on(YOURS.includes(f.layer as Why) ? "you" : f.layer));
      if (x !== n) for (const s of lit) if (servicesAt(x).includes(s)) all.push({ layer: "service", name: service(s).name, small: "", value: "" });
      if (x.maps.length && x === n) all.push({ layer: "floors", name: "Floor map", small: "", value: x.maps.length > 1 ? String(x.maps.length) : "" });
      if (group?.what && group.nodes.includes(x)) all.push({ layer: "loot", name: group.what, small: "", value: "" });
      return all;
    };
    return tipOf(atlas, n, title, of, more, servicesAt, now);
  };

  // ── The panel and the search ──────────────────────────────────────────────
  const panel = $derived(panelOf({ atlas, at: about, here: you, trip, kind, finds: shows, services: servicesAt }));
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
    if (e.key === "Escape" && asked) return void (asked = null);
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

<svelte:window {onkeydown} onpointerdown={(e) => (e.target as HTMLElement).closest(".ask") || (asked = null)} onwheel={() => (asked = null)} />

<BarLead>
  <div class="find" bind:this={find} onfocusin={() => (looking = true)} onfocusout={(e) => (looking = !!find?.contains(e.relatedTarget as HTMLElement | null))}>
    <SearchField
      {@attach pageSearch}
      class="w-70"
      value={v.q}
      onsearch={(q) => url.set("q", q)}
      onkeydown={onfind}
      placeholder="Planet, station or outpost"
      label="Search places"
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
</BarLead>

<div class="frame">
  <StarStage bind:this={stage} {glows} {voyage} clock={now} left={navStore.left} follows={follow} {rides} onfollow={(on) => (follow = on)} {atlas} {at} {kind} {marks} {legs} {went} been={often} {flying} onground={(body, spot, place, x, y) => (asked = { body, spot, place, x, y })} {lit} covered={344} corner={layers.length ? [184, legend + 24] : [0, 0]} {tip} resting={!!outside && !inside} relief={mapStore.relief} onglobe={(id) => loadRelief(channel, id)} land={mapStore.land} floats={mapStore.floats} outside={mapStore.outside} trouble={(id) => !!mapStore.outsideError(id)} {spots} {inside} spot={v.sel} {pointed} onland={(body, spot) => loadLand(channel, body, spot)} onplace={(id) => loadOutside(channel, id)} onspot={(row) => url.set("sel", row)} {onopen} onaway={leave} onpick={onmap} onenter={(n) => go({ ...home(system), sel: n.id })} oninto={into} ondown={go} onup={() => go(upFrom(atlas, at))}>
    {#if layers.length}
      <LayerLegend {layers} shown={layers.map((l) => l.id).filter(on)} ores={layerStore.ores} ore={ore?.id ?? ""} {services} {picked} bind:height={legend} ontoggle={toggle} onore={showOre} onservices={showServices} since={since.value} onsince={(d) => (since.value = d)} />
    {/if}
    {#if navStore.here || navStore.target}
      <FlightCard here={navStore.here} way={navStore.way} missed={navStore.missed} target={targetName} on={navStore.here ? (atlas.nodes.get(navStore.here.body)?.name ?? null) : null} lacks={navStore.lacks} onshow={showFlight} onstop={() => flyTo(null)} />
    {/if}
    {#if asked}
      <div class="ask" data-panel role="menu" tabindex="-1" use:focusFirst style="left: min({asked.x}px, 100% - 550px); top: min({asked.y}px, 100% - 90px)">
        <button type="button" role="menuitem" onclick={(e) => answer(e, "fly")}>{asked.place ? `Fly to ${asked.place.name}` : "Fly here"}</button>
        <button type="button" role="menuitem" onclick={(e) => answer(e, "here")}>My ship is here</button>
      </div>
    {/if}
    <!-- Hidden, not gone: it is still scrolled to the same row afterwards. -->
    <div class:beneath={inside}>
      <StarPane
        {atlas}
        {panel}
        yours={at.group ? [] : around(atlas, yours, panel.body?.system ?? system, panel.body)}
        {away}
        {refuel}
        {now}
        stops={trip?.stops ?? []}
        sel={about.sel}
        here={you}
        {kind}
        {facts}
        offer={(n) => offerOf(servicesAt(n), mapStore.about(n))}
        {lit}
        onpick={(n) => pick(n, panel.key)}
        onfind={(n) => pick(n, null)}
        ongo={goPanel}
        onhop={hop}
        onkind={only}
        oninto={into}
        onfly={flyThere}
        onsurface={() => panel.body && go({ system, sel: panel.body.id, globe: true, list: "", group: null })}
      />
    </div>
  </StarStage>
  {#if inside}
    {#if mapStore.outsideError(inside.id)}
      <div class="state">
        <p class="error">{mapStore.outsideError(inside.id)}</p>
        <Button variant="secondary" onclick={() => loadOutside(channel, inside.id)}>Try again</Button>
      </div>
    {/if}
    {#key inside.id}
      <PlacePane
        {atlas}
        node={inside}
        marks={insideMarks}
        about={{ facts: facts(inside), offer: offerOf(servicesAt(inside), mapStore.about(inside)), lit }}
        here={you}
        {now}
        sel={v.sel}
        bind:over={pointed}
        onshow={showSpot}
        ongo={go}
        onpick={(n) => pick(n, null)}
        {onopen}
        onfly={flyThere}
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
        here={you}
        {now}
        onleave={leave}
        ongo={go}
        onpick={(n) => pick(n, null)}
        {onopen}
      />
    {/key}
  {/if}
</div>
{#if settingsStore.current?.telemetry_enabled}
  <VoyageStrip {atlas} {voyage} {next} loading={plansStore.loading} {sel} low={low ? reached.length : null} onshow={(n) => pick(n, null)} />
{/if}

<style>
  .ask {
    position: absolute;
    z-index: 9;
    min-width: 150px;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    box-shadow: var(--shadow-panel);
    cursor: auto;
  }
  .ask button {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    padding: 6px 10px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    white-space: nowrap;
    color: var(--text);
    cursor: pointer;
  }
  .ask button:hover,
  .ask button:focus-visible {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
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
  .state :global(button) {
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
    outline: 2px solid var(--primary);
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
