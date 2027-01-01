// What the star map tells My Items about its places: the planet each one
// belongs to, and the order of the planets.

import { isMoon, nearTo, systemOf, upOf, type Atlas, type Node } from "$lib/maps/star/atlas";
import { DARK, type Heavens } from "./model/places";

export function heavensOf(atlas: Atlas | null, place: (key: string) => Node | null): Heavens {
  if (!atlas) return DARK;
  return {
    of: (key) => {
      const n = key ? place(key) : null;
      if (!n || n.kind === "planet" || n.kind === "moon" || n.kind === "marker") return null;
      const near = upOf(atlas, n) ?? (n.around ? (atlas.nodes.get(n.around) ?? null) : nearTo(systemOf(atlas, n), n));
      const planet = near && isMoon(near) ? upOf(atlas, near) : near;
      return { planet: planet?.name ?? "", kind: n.kind };
    },
    systems: [...atlas.systems.keys()],
    planets: (system) => atlas.systems.get(system)?.planets.map((p) => p.name) ?? [],
    hue: (system, planet) => atlas.systems.get(system)?.planets.find((p) => p.name === planet)?.hue ?? "",
  };
}
