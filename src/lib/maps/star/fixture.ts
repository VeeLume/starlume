// A small star map for the tests: one planet with a moon, a town, a station
// in low orbit and two outposts, a rest stop at L4 and one at L1, and a gateway to a second
// system with one place.

import type { StarPlace, StarMap } from "$lib/bindings";
import { atlasOf } from "./atlas";

const place = (p: Partial<StarPlace> & Pick<StarPlace, "id" | "kind" | "position">): StarPlace => ({
  name: p.id,
  outpost: null,
  at: null,
  offset: null,
  point: null,
  around: null,
  refinery: false,
  maps: [],
  outside: false,
  ...p,
});
const R = 1000;
const on = (id: string, dir: [number, number, number], outpost: StarPlace["outpost"] = null, high = 0): StarPlace => {
  const offset = dir.map((v) => v * (R + high)) as [number, number, number];
  return place({ id, kind: outpost ? "outpost" : "city", outpost, at: "Rock", offset, position: [10 + offset[0] / 1e6, offset[1] / 1e6, offset[2] / 1e6] });
};

export const MAP: StarMap = {
  systems: [
    {
      name: "One",
      bodies: [
        { id: "Rock", name: "Rock", code: "one1", moonOf: null, position: [10, 0, 0], radius: R, air: true, day: 2.5 },
        { id: "Pebble", name: "Pebble", code: "one1a", moonOf: "Rock", position: [10.05, 0, 0], radius: 200, air: false, day: 2.5 },
        { id: "Ice", name: "Ice", code: "one2", moonOf: null, position: [0, 40, 0], radius: 900, air: true, day: 2.5 },
      ],
      places: [
        on("Town", [0, -1, 0]),
        { ...on("Harbor", [1, 0, 0], null, 400), kind: "station" },
        on("Farm", [0, 0, 1], "camp"),
        on("Mine", [0, -0.6, 0.8], "mining"),
        place({ id: "Stop", name: "ROK-L4 Long Name", kind: "station", point: "ROK L4", around: "Rock", position: [5, 8.7, 0] }),
        place({ id: "Near", name: "ROK-L1 Near Name", kind: "station", point: "ROK L1", around: "Rock", position: [9, 0, 0] }),
        place({ id: "Gate", name: "Two Gateway", kind: "gateway", position: [-30, 0, 2] }),
      ],
    },
    {
      name: "Two",
      bodies: [],
      places: [
        place({ id: "Back", name: "One Gateway", kind: "gateway", position: [6, 0, 0] }),
        place({ id: "Den", kind: "station", position: [0, 0, 0] }),
      ],
    },
  ],
  links: [
    ["Gate", "Back"],
    ["Back", "Gate"],
  ],
};
export const atlas = atlasOf(MAP);
export const node = (id: string) => atlas.nodes.get(id)!;
