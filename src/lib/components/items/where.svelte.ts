// My Items' places with what the star map knows of them: their planet, and
// the order of the planets.

import { itemsStore } from "$lib/state/items.svelte";
import { loadAtlas, locate, mapStore } from "$lib/state/maps.svelte";
import { heavensOf } from "./heavens";
import { placesOf, type Heavens, type Places } from "./model/places";

const _sky = $derived(heavensOf(mapStore.atlas, mapStore.place));
const _places = $derived(itemsStore.tree ? placesOf(itemsStore.tree, _sky) : null);

export const whereStore = {
  get sky(): Heavens {
    return _sky;
  },
  /** Null with the inventory. */
  get places(): Places | null {
    return _places;
  },
};

/** The star map, and which of its places yours are. */
export async function loadWhere(channel: string): Promise<void> {
  const tree = itemsStore.tree;
  if (!tree) return;
  await loadAtlas(channel);
  await locate(channel, placesOf(tree).spots.map((s) => s.key));
}
