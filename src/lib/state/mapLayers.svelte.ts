// What your modules put on the Map (a derived view of their stores, frontend
// rule 1): the next trip from Plans, where your items are, and where an ore
// is found. A layer whose module is off, or that has nothing, is not there.

import type { FinderView, PlaceNodeView, Service, Track } from "$lib/bindings";
import { flown, type Stop } from "$lib/maps/star/layers";
import type { Node } from "$lib/maps/star/atlas";
import { SERVICES } from "$lib/maps/star/services";
import { fromContracts, fromPlans, fromStored, goalsOf, namesIn, type Errand } from "$lib/maps/star/yours";
import { oreName } from "$lib/ores";
import { namesOf } from "$lib/modules/mining/format";
import { trackLabel } from "$lib/modules/plans/model";
import { dataStore } from "./data.svelte";
import { itemsStore, loadFinder } from "./items.svelte";
import { locate, mapStore } from "./maps.svelte";
import { loadMiningAreas, loadMiningCatalog, miningStore } from "./mining.svelte";
import { loadBoard, plansStore } from "./plans.svelte";
import { sessionStore } from "./session.svelte";
import { settingsStore } from "./settings.svelte";

export interface Trip {
  title: string;
  stops: Stop[];
  jumps: number;
}
export interface Held {
  items: number;
  ships: number;
}

const on = (module: string) => settingsStore.current?.enabled_modules.includes(module) ?? false;

/** Read what the layers draw from; each store shows its cache meanwhile. */
export async function loadLayers(channel: string): Promise<void> {
  await Promise.all([
    on("plans") && loadBoard(channel),
    on("items") && loadFinder(channel),
    on("mining") && loadMiningAreas(channel),
    on("mining") && loadMiningCatalog(channel),
  ]);
}

// ── The trip ────────────────────────────────────────────────────────────────
const track = $derived.by<Track | null>(() => {
  const tracks = on("plans") ? plansStore.board(dataStore.channel)?.tracks : null;
  const found = tracks?.tracks.find((t) => t.kind === tracks.next);
  return found?.trip.stops.length ? found : null;
});
const trip = $derived.by<Trip | null>(() => {
  const atlas = mapStore.atlas;
  if (!track || !atlas) return null;
  const stops = track.trip.stops.map((s) => {
    const [first, ...more] = s.steps;
    return {
      node: mapStore.place(s.site),
      name: s.place,
      what: first ? (more.length ? `${first.title} and ${more.length} more` : first.title) : "",
      gm: s.leg?.gm ?? null,
      crosses: !!s.leg?.crosses,
    };
  });
  return { title: trackLabel(track.kind), ...flown(atlas, stops) };
});

// ── Your items ──────────────────────────────────────────────────────────────
/** By the game's key of the place. A part on a ship or a gun counts with
 *  what it is on; what is bricked is of no use to anyone. */
function heldBy(finder: FinderView): Map<string, Held> {
  const out = new Map<string, Held>();
  const add = (key: string | undefined, what: keyof Held) => {
    if (!key) return;
    const held = out.get(key) ?? { items: 0, ships: 0 };
    held[what]++;
    out.set(key, held);
  };
  for (const i of finder.items) if (!i.fitted && i.ownership !== "bricked") add(i.place.key, "items");
  for (const s of finder.ships) if (s.ownership !== "bricked") add(s.place?.key, "ships");
  return out;
}
const heldKeys = $derived(on("items") && itemsStore.finder ? heldBy(itemsStore.finder) : new Map<string, Held>());
const held = $derived.by(() => {
  const out = new Map<string, Held>();
  for (const [key, h] of heldKeys) {
    const n = mapStore.place(key);
    if (!n) continue;
    const at = out.get(n.id) ?? { items: 0, ships: 0 };
    out.set(n.id, { items: at.items + h.items, ships: at.ships + h.ships });
  }
  return out;
});

// ── What is there for you ───────────────────────────────────────────────────
const board = $derived(on("plans") ? plansStore.board(dataStore.channel) : null);
const names = $derived(mapStore.atlas ? namesIn(mapStore.atlas) : []);
/** Contracts end with the game run that has them: only of a live one. */
const goals = $derived(on("session") && sessionStore.current?.live ? goalsOf(sessionStore.current.timeline) : []);
const yours = $derived.by<Errand[]>(() => {
  const atlas = mapStore.atlas;
  if (!atlas) return [];
  const plans = new Map(board?.plans.map((p) => [p.id, p.name || p.title]));
  return [...fromContracts(atlas, names, goals, sessionStore.current?.marks ?? []), ...fromPlans(board?.steps ?? [], plans, mapStore.place), ...fromStored(atlas, held)];
});

// ── Ores ────────────────────────────────────────────────────────────────────
interface Ore {
  id: string;
  name: string;
}
const ores = $derived.by<Ore[]>(() => {
  if (!on("mining") || !miningStore.areas?.places || !miningStore.catalog) return [];
  const names = namesOf(miningStore.catalog);
  const ids = new Set(miningStore.areas.areas.flatMap((a) => a.rocks.flatMap((r) => r.ores.map((o) => o.element))));
  return [...ids]
    .flatMap((id) => (names.has(id) ? [{ id, name: oreName(names.get(id)!) }] : []))
    .sort((a, b) => a.name.localeCompare(b.name));
});
/** Every place of the rock finder's tree with rocks; a field stands for many
 *  places and has none of its own. */
const spawns = $derived.by(() => {
  const out: PlaceNodeView[] = [];
  const walk = (list: PlaceNodeView[]) => {
    for (const n of list) {
      if (n.kind !== "field" && n.areas.length) out.push(n);
      walk(n.children);
    }
  };
  if (on("mining")) for (const s of miningStore.places ?? []) walk(s.nodes);
  return out;
});
/** The share of a place's rocks that hold an ore, by place. */
export function oreAt(ore: string): Map<string, number> {
  const shares = new Map<string, number>();
  for (const a of miningStore.areas?.areas ?? []) {
    let [all, of] = [0, 0];
    for (const r of a.rocks) {
      all += r.share;
      of += r.share * (r.ores.find((o) => o.element === ore)?.chance ?? 0);
    }
    if (of) shares.set(a.id, of / all);
  }
  const out = new Map<string, number>();
  for (const n of spawns) {
    const best = Math.max(0, ...n.areas.map((a) => shares.get(a) ?? 0));
    const node = best && mapStore.place(n.id);
    if (node) out.set(node.id, Math.max(best, out.get(node.id) ?? 0));
  }
  return out;
}

// ── Services ────────────────────────────────────────────────────────────────
/** What there is at a place: by UEX, and the refineries by the game's own
 *  data, which is there without UEX too. */
export function servicesAt(n: Node): Service[] {
  const all = mapStore.about(n)?.services ?? [];
  return n.refinery && !all.includes("refinery") ? SERVICES.filter((s) => s === "refinery" || all.includes(s)) : all;
}
const served = $derived.by(() => {
  const out = new Map<Service, Node[]>();
  for (const n of mapStore.atlas?.nodes.values() ?? []) for (const s of servicesAt(n)) out.set(s, [...(out.get(s) ?? []), n]);
  return out;
});

export const layerStore = {
  /** The next trip Plans suggests; null without one. */
  get trip() {
    return trip;
  },
  /** Your contracts, plans and stored items, at the places they are about. */
  get yours() {
    return yours;
  },
  /** Everything a rock can hold, by name. */
  get ores() {
    return ores;
  },
  /** The places that have each service. */
  get served(): ReadonlyMap<Service, Node[]> {
    return served;
  },
};

/** Find the places behind the layers' keys, as they come in. */
export function locateLayers(): void {
  const channel = dataStore.channel;
  if (!channel || !mapStore.atlas) return;
  const keys = [...(track?.trip.stops.map((s) => s.site) ?? []), ...(board?.steps.flatMap((s) => s.at?.site ?? []) ?? []), ...heldKeys.keys(), ...spawns.map((n) => n.id)];
  void locate(channel, keys);
}
