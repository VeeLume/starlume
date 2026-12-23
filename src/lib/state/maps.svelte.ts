// The Map page's data (frontend rule "stores own data"): the places that
// have floor plans, and the plans opened last. A plan is a few megabytes,
// so only some are held; Rust reads the others from their files in no time.

import { commands, type MapSiteView, type PlaceMap } from "$lib/bindings";
import { dataStore } from "./data.svelte";

const HELD = 4;

let _sites = $state.raw<MapSiteView[]>([]);
/** By place, the last one asked for at the end. Raw: replaced, never edited. */
let _maps = $state.raw<[string, PlaceMap][]>([]);
let _loading = $state<string | null>(null);
let _error = $state<{ id: string; message: string } | null>(null);
/** The build the maps are of. */
let _from = "";
let _req = 0;

export const mapStore = {
  get sites() {
    return _sites;
  },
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

/** Read a place's floor plans unless they are held. The first time in a
 *  build this takes some seconds: they are made from the game files. */
export async function loadMap(channel: string, id: string): Promise<void> {
  const build = dataStore.statuses.find((s) => s.channel === channel);
  const from = `${channel}|${build?.version}|${build?.build_id}`;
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
