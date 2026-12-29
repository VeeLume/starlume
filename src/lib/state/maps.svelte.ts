// The Map page's data (frontend rule "stores own data"): the star map, where
// you are on it, the places that have floor plans, and the plans opened
// last. A plan is a few megabytes, so only some are held; Rust reads the
// others from their files in no time.

import { listen } from "@tauri-apps/api/event";
import { commands, type MapSiteView, type PlaceMap, type StarHereView, type StarServicesView } from "$lib/bindings";
import { outsideOf, type Outside } from "$lib/maps/outside/model";
import { atlasOf, type Atlas, type Node } from "$lib/maps/star/atlas";
import { landOf, type Land } from "$lib/maps/star/land";
import type { Vec } from "$lib/maps/star/vec";
import { reliefOf, type Relief } from "$lib/maps/star/relief";
import { dataStore } from "./data.svelte";
import { refreshPrices } from "./itemCatalog.svelte";

const HELD = 4;
/** Of fifty megabytes each. */
const RELIEFS = 2;

let _sites = $state.raw<MapSiteView[]>([]);
/** By place, the last one asked for at the end. Raw: replaced, never edited. */
let _maps = $state.raw<[string, PlaceMap][]>([]);
let _loading = $state<string | null>(null);
let _error = $state<{ id: string; message: string } | null>(null);
/** The build the maps are of. */
let _from = "";
let _req = 0;

/** The places last looked at from outside, the newest at the end: some
 *  megabytes each, and one goes back and forth between neighbours. */
let _outsides = $state.raw<{ id: string; from: string; outside: Outside }[]>([]);
const OUTSIDES = 3;
let _outsideErrors = $state.raw<Record<string, string>>({});
const _outsideAsked = new Set<string>();

/** The ground of the bodies looked at last, by body; `null`: it has none. */
let _reliefs = $state.raw<[string, Relief | null][]>([]);
/** The build they are of, and what is being read. */
let _reliefFrom = "";
const _reliefAsked = new Set<string>();

/** The ground one looks at from close by, of one body at a time. */
let _land = $state.raw<{ body: string; from: string; land: Land | null } | null>(null);
/** Of which body more of it is being read, and where one is by now. */
let _landAsked: { body: string; from: string; next: Vec | null } | null = null;
/** Places that turned out to stand on no ground. */
let _floats = $state.raw<ReadonlySet<string>>(new Set());

let _atlas = $state.raw<Atlas | null>(null);
let _atlasError = $state("");
/** The build the star map is of. */
let _atlasFrom = "";
let _here = $state<StarHereView | null>(null);
/** The place each of the game's keys is at or in; `null`: none on the map. */
let _where = $state.raw<ReadonlyMap<string, string | null>>(new Map());
/** What one can get done at each place, by the place's id. */
let _about = $state.raw<ReadonlyMap<string, StarServicesView>>(new Map());
/** The build and the prices they were read with. */
let _aboutFrom = "";
let _prices = 0;

const buildOf = (channel: string): string => {
  const build = dataStore.statuses.find((s) => s.channel === channel);
  return `${channel}|${build?.version}|${build?.build_id}`;
};

export const mapStore = {
  get sites() {
    return _sites;
  },
  /** Every body and place; null until loaded. */
  get atlas() {
    return _atlas;
  },
  get atlasError() {
    return _atlasError;
  },
  /** Where you were last, by the Session Log: a place or a body; null when
   *  nothing tells, or in open space. */
  get here(): Node | null {
    return (_here?.place && _atlas?.nodes.get(_here.place)) || null;
  },
  /** The system you were in last, open space included. */
  get hereSystem(): string | null {
    return (_here && _atlas?.systems.has(_here.system) && _here.system) || null;
  },
  /** The place a key of the game's is at, once `locate` has asked. */
  place: (key: string): Node | null => _atlas?.nodes.get(_where.get(key) ?? "") ?? null,
  /** What there is at a place, by UEX; null where UEX has nothing. */
  about: (n: Node): StarServicesView | null => _about.get(n.id) ?? null,
  outside: (id: string): Outside | null => _outsides.find((o) => o.id === id)?.outside ?? null,
  /** A body's ground; `undefined` until it is read, `null` without any. */
  relief: (id: string): Relief | null | undefined => _reliefs.find(([k]) => k === id)?.[1],
  /** The ground close by, of a body; `undefined` until it is read, `null`
   *  for one without any. */
  land: (body: string): Land | null | undefined => (_land?.body === body ? _land.land : undefined),
  floats: (place: string): boolean => _floats.has(place),
  /** Why a place could not be read from outside; empty without a reason. */
  outsideError: (id: string): string => _outsideErrors[id] ?? "",
  /** The place being read right now. */
  get loading() {
    return _loading;
  },
  map: (id: string): PlaceMap | undefined => _maps.find(([k]) => k === id)?.[1],
  error: (id: string): string | null => (_error?.id === id ? _error.message : null),
};

export async function loadMapSites(): Promise<void> {
  if (!_sites.length) _sites = await commands.mapSites();
}

/** The star map of `channel` and where you are on it. Cache-first: the map
 *  is read once per build, your place each time. */
export async function loadAtlas(channel: string): Promise<void> {
  const from = buildOf(channel);
  if (from !== _atlasFrom) {
    _atlasFrom = from;
    _atlas = null;
    _here = null;
    _where = new Map();
  }
  // Both at once: the map opens in the system you are in.
  const [map, here] = await Promise.all([_atlas ? null : commands.starMap(channel), commands.starHere(channel)]);
  if (from !== _atlasFrom) return;
  if (here.status === "ok") _here = here.data;
  if (!map) return;
  _atlasError = map.status === "ok" ? "" : map.error.message;
  if (map.status === "ok") _atlas = atlasOf(map.data);
}

/** Find the places these keys (a storage's, a trip stop's) are at. */
export async function locate(channel: string, keys: Iterable<string>): Promise<void> {
  const from = buildOf(channel);
  const asked = [...new Set(keys)].filter((k) => k && !_where.has(k));
  if (from !== _atlasFrom || !asked.length) return;
  const result = await commands.starPlaces(channel, asked);
  if (from !== _atlasFrom || result.status === "error") return;
  _where = new Map([..._where, ...asked.map((k, i): [string, string | null] => [k, result.data[i]])]);
}

/** What there is at the places: from the lists UEX left on disk, then the
 *  ones that are due are fetched (no-op offline) and read again. */
export async function loadServices(channel: string): Promise<void> {
  const from = `${buildOf(channel)}|${_prices}`;
  if (from === _aboutFrom) return;
  _aboutFrom = from;
  const result = await commands.starServices(channel);
  if (from === _aboutFrom && result.status === "ok") _about = new Map(result.data.map((s) => [s.place, s]));
}
let _listening = false;
let _open: (() => string) | null = null;
/** Keep them current while the map is open. */
export function watchServices(channel: () => string): () => void {
  _open = channel;
  if (!_listening) {
    // For the app's life: a visit after the change has to know of it too.
    _listening = true;
    void listen("uex:changed", () => {
      _prices++;
      const c = _open?.();
      if (c) void loadServices(c);
    });
  }
  void refreshPrices();
  return () => void (_open = null);
}

/** Read a place's floor plans unless they are held. The first time in a
 *  build this takes some seconds: they are made from the game files. */
export async function loadMap(channel: string, id: string): Promise<void> {
  const from = buildOf(channel);
  if (from !== _from) {
    _from = from;
    _maps = [];
  }
  const held = _maps.find(([k]) => k === id);
  const mine = ++_req;
  _error = null;
  if (held) {
    _loading = null;
    _maps = [..._maps.filter((m) => m !== held), held];
    return;
  }
  _loading = id;
  const result = await commands.mapPlace(channel, id);
  // Another build's plan is of no use; one of this build is kept even if
  // another place has been opened since.
  if (from === _from && result.status === "ok") {
    _maps = [..._maps.filter(([k]) => k !== id), [id, result.data] as [string, PlaceMap]].slice(-HELD);
  }
  if (mine !== _req) return;
  _loading = null;
  if (result.status === "error") _error = { id, message: result.error.message };
}

/** Read what a place looks like from outside, unless it is held. The first
 *  time in a build this takes some seconds, like a floor plan. */
export async function loadOutside(channel: string, id: string): Promise<void> {
  const from = buildOf(channel);
  const asked = `${from}|${id}`;
  if (_outsideErrors[id]) _outsideErrors = { ..._outsideErrors, [id]: "" };
  if (_outsides.some((o) => o.from !== from)) _outsides = _outsides.filter((o) => o.from === from);
  const held = _outsides.find((o) => o.id === id);
  if (held) {
    if (_outsides.at(-1) !== held) _outsides = [..._outsides.filter((o) => o !== held), held];
    return;
  }
  if (_outsideAsked.has(asked)) return;
  _outsideAsked.add(asked);
  // What lies where first: it is what reads the game files, once.
  const view = await commands.mapOutside(channel, id);
  const data = view.status === "ok" ? await commands.mapOutsideData(channel, id) : view;
  _outsideAsked.delete(asked);
  // Another build's is of no use.
  if (from !== buildOf(channel)) return;
  if (view.status === "error" || data.status === "error") {
    const message = view.status === "error" ? view.error.message : data.status === "error" ? data.error.message : "";
    _outsideErrors = { ..._outsideErrors, [id]: message };
    return;
  }
  // Raw bytes, whatever the generated type says (`RawBytes`).
  const outside = outsideOf(view.data, data.data as unknown as ArrayBuffer);
  _outsides = [..._outsides, { id, from, outside }].slice(-OUTSIDES);
  if (!view.data.stands) _floats = new Set([..._floats, id]);
}

/** Read the ground of a planet or moon, unless it is held. The first time in
 *  a build this takes some seconds; the globe shows a stand-in meanwhile, and
 *  keeps it if the ground cannot be read. */
export async function loadRelief(channel: string, id: string): Promise<void> {
  const from = buildOf(channel);
  if (from !== _reliefFrom) {
    _reliefFrom = from;
    _reliefs = [];
    _land = null;
    _reliefAsked.clear();
  }
  const held = _reliefs.find(([k]) => k === id);
  if (held) {
    _reliefs = [..._reliefs.filter((r) => r !== held), held];
    return;
  }
  if (_reliefAsked.has(id)) return;
  _reliefAsked.add(id);
  const result = await commands.mapRelief(channel, id);
  if (from !== _reliefFrom) return;
  _reliefAsked.delete(id);
  if (result.status === "error") console.warn(`no ground for ${id}: ${result.error.message}`);
  // Raw bytes, whatever the generated type says (`RawBytes`).
  const relief = result.status === "ok" ? reliefOf(result.data as unknown as ArrayBuffer) : null;
  _reliefs = [..._reliefs, [id, relief] as [string, Relief | null]].slice(-RELIEFS);
}

/** Read the ground around a point of a body (m from its middle). One read
 *  at a time: the last point asked for meanwhile is next. The first one of a
 *  body takes a second or two, the others a part of one. */
export async function loadLand(channel: string, body: string, at: Vec): Promise<void> {
  const from = buildOf(channel);
  if (_landAsked?.body === body && _landAsked.from === from) return void (_landAsked.next = at);
  const asked = (_landAsked = { body, from, next: at as Vec | null });
  while (asked.next && asked === _landAsked) {
    const to = asked.next;
    asked.next = null;
    const result = await commands.mapLand(channel, body, to);
    if (asked !== _landAsked) return;
    if (result.status === "error") {
      console.warn(`no ground of ${body}: ${result.error.message}`);
      if (_land?.body !== body) _land = { body, from, land: null };
      break;
    }
    // Raw bytes, whatever the generated type says (`RawBytes`).
    _land = { body, from, land: landOf(result.data as unknown as ArrayBuffer) };
  }
  _landAsked = null;
}
/** The map is closed: what Rust holds of the ground can go. */
export function leaveMap(): void {
  void commands.mapLeave();
}
