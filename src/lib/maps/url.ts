// The Map page's place in the app's history: the star map and a floor plan
// are one page, so they share one address and going back works across both.

import { createBrowseState } from "@veelume/ui";

export const createMapUrl = () =>
  createBrowseState({
    q: { kind: "text" },
    /** The star map: system, picked place, down at the surface, the list it
     *  was picked from, places opened together, one kind of outpost. */
    in: { kind: "one", default: "", narrows: false },
    place: { kind: "one", default: "", narrows: false },
    deep: { kind: "one", default: "", narrows: false },
    list: { kind: "one", default: "", narrows: false },
    group: { kind: "one", default: "", narrows: false },
    kind: { kind: "one", default: "", narrows: false },
    /** What `group` has in common, where another page asked for it: an
     *  item that drops there. */
    for: { kind: "one", default: "", narrows: false },
    /** Around the picked place, in 3D. */
    out: { kind: "one", default: "", narrows: false },
    /** A floor plan: whose, which floor, one kind of thing, the picked one. */
    at: { kind: "one", default: "", narrows: false },
    floor: { kind: "one", default: "", narrows: false },
    type: { kind: "one", default: "", narrows: false },
    sel: { kind: "one", default: "", narrows: false },
  });
export type MapUrl = ReturnType<typeof createMapUrl>;

/** The map with these places on it (their ids there), and what for. One place
 *  opens as itself. */
export function mapHref(places: string[], what: string): string {
  const to = new URLSearchParams(places.length === 1 ? { place: places[0] } : { group: places.join(","), for: what });
  return `/map?${to}`;
}
