// The Items page's data (frontend rule "stores own data"): the list with each
// item's sources and the places they are at, the ships missions spawn, and the
// items opened so far. Reference data plus cached prices, so a visit reads it again only when the build or the prices
// changed; the old list stays on screen while it does (rule 2).

import { listen } from "@tauri-apps/api/event";
import { commands, type CatalogBoxNameView, type CatalogDetailView, type CatalogItemView, type UexStatusView } from "$lib/bindings";
import { entriesOf, placesOf, type Entry, type Place } from "$lib/catalog/browse";
import { shelve, type Shelved } from "$lib/catalog/model";
import { shipsOf, type Ship } from "$lib/catalog/ships";
import { dataStore } from "./data.svelte";

// Raw: six thousand items replaced whole, never edited.
let _items = $state.raw<Shelved[] | null>(null);
let _places = $state.raw<Place[]>([]);
let _boxes = $state.raw<CatalogBoxNameView[]>([]);
/** Worked out by the first page that asks. */
const _entries = $derived(entriesOf(_items ?? []));
let _ships = $state.raw<Ship[] | null>(null);
/** How many items have a source: what the page counts. */
const _listed = $derived(_items ? _items.filter((x) => x.item.sources.length).length : null);
let _details = $state.raw<Record<string, CatalogDetailView>>({});
let _prices = $state<UexStatusView | null>(null);
let _loading = $state(false);
let _error = $state("");
let _channel: string | null = null;
/** The build and the prices the list was read from. */
let _from = "";
let _req = 0;
let _listening = false;
/** Open Items pages: a change reads the list again only for one. */
let _watching = 0;

export const itemCatalog = {
  /** The list on its shelves; null until the first load. */
  get items() {
    return _items;
  },
  /** The list as the Items page's rows: an armour and its colours are one. */
  get entries(): Entry[] {
    return _entries;
  },
  /** Where items are sold and found: an item's `shops` and `loot` point here. */
  get places() {
    return _places;
  },
  /** The kinds of loot container: an item's `loot` points here. */
  get boxes() {
    return _boxes;
  },
  /** How many of them have a known source; null until the first load. */
  get listed() {
    return _listed;
  },
  /** The ships missions spawn; null until the first load. */
  get ships() {
    return _ships;
  },
  /** Where the shop prices stand; null until asked. */
  get prices() {
    return _prices;
  },
  get loading() {
    return _loading;
  },
  get error() {
    return _error;
  },
  /** An opened item's detail; undefined until it is read. */
  detail: (guid: string): CatalogDetailView | undefined => _details[guid],
};

/** While the page is open, a change of build or prices reloads the list.
 *  Returns the way out. */
export function watchItemCatalog(): () => void {
  _watching++;
  return () => void _watching--;
}

/** Read the list for `channel` unless the one held is current. */
export async function loadItemCatalog(channel: string): Promise<void> {
  if (!_listening) {
    // For the app's life: a visit after the change has to know of it too.
    _listening = true;
    const stale = () => {
      _from = "";
      if (_channel && _watching > 0) void loadItemCatalog(_channel);
    };
    void listen("uex:changed", stale);
    void listen("data:changed", stale);
  }
  if (channel !== _channel) {
    _channel = channel;
    _items = null;
    _ships = null;
    _details = {};
    _from = "";
  }
  const mine = ++_req;
  _loading = true;
  _prices = await commands.uexStatus();
  if (mine !== _req) return;
  const build = dataStore.statuses.find((s) => s.channel === channel);
  const from = `${build?.version}|${build?.build_id}|${_prices.fetchedAt}`;
  if (_items && from === _from) {
    _loading = false;
    return;
  }
  const [items, ships] = await Promise.all([commands.catalogItems(channel), commands.catalogShips(channel)]);
  if (mine !== _req) return;
  _loading = false;
  if (items.status === "error" || ships.status === "error") {
    _error = items.status === "error" ? items.error.message : ships.status === "error" ? ships.error.message : "";
    return;
  }
  _error = "";
  _from = from;
  _details = {};
  _places = placesOf(items.data.places);
  _boxes = items.data.boxes;
  _items = shelve(items.data.items);
  _ships = shipsOf(ships.data);
}

/** Read one item's sources in full. */
export async function loadItemDetail(channel: string, item: CatalogItemView): Promise<void> {
  const guid = item.guids[0];
  if (_details[guid]) return;
  const result = await commands.catalogItem(channel, item.guids, item.name);
  if (channel !== _channel) return;
  if (result.status === "ok") {
    _error = "";
    _details = { ..._details, [guid]: result.data };
  } else {
    _error = result.error.message;
  }
}

/** Fetch the price lists that are due: with Ships off nothing else does.
 *  `uex:changed` brings the list up to date. No-op offline. */
export async function refreshPrices(): Promise<void> {
  const status = await commands.uexStatus();
  _prices = status;
  if (!status.online) return;
  await commands.uexRefresh();
  _prices = await commands.uexStatus();
}
