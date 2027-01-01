// Where your things are, as one looks for it (decision "My Items holds a place
// and a kind together"): a place is its storage and its hangar together, each
// to pick alone too. The overview lists them by system and planet, always in
// the same order and never by how much is there, so a station is found where
// it is in space. Pure: what the star map knows comes in as `Sky`.

import type { StarKind } from "$lib/bindings";
import { areaOf, type AreaKind, type Node, type PlaceNode, type Tree } from "./tree";

export interface Area {
  id: string;
  name: string;
  kind: AreaKind | "none";
}
export interface Spot {
  id: string;
  /** "HUR-L1", "Lorville". */
  name: string;
  /** What its name leaves out: "Green Glade Station". */
  rest: string;
  /** "" for what is with you or nowhere. */
  system: string;
  /** The planet it is at, "" when it is at none. */
  planet: string;
  /** The moon of that planet it is on. */
  moon: string;
  /** The game's key of it. */
  key: string;
  areas: Area[];
}

/** What the star map says of a place. */
export interface Sky {
  planet: string;
  kind: StarKind;
}
export interface Heavens {
  of: (key: string) => Sky | null;
  /** Systems, and a system's planets from the star out. */
  systems: string[];
  planets: (system: string) => string[];
  /** The token of a planet's colour on the map, "" without one. */
  hue: (system: string, planet: string) => string;
}
/** Without the star map. */
export const DARK: Heavens = { of: () => null, systems: [], planets: () => [], hue: () => "" };

/** Ships that stand in no place one can read. */
export const AWAY: Spot = nowhere("g-away", "Place not readable");
export const UNSPAWNED: Spot = nowhere("g-none", "Not spawned yet");
function nowhere(id: string, name: string): Spot {
  return { id, name, rest: "", system: "", planet: "", moon: "", key: "", areas: [{ id, name: "", kind: "none" }] };
}

const AREA_NAME: Partial<Record<AreaKind, string>> = { storage: "Storage", hangar: "Hangar", adrift: "Left in space" };

/** "HUR-L1 Green Glade Station" goes by its point: that is how one flies there. */
export function shortPlace(name: string): { name: string; rest: string } {
  const m = name.match(/^([A-Z]{3}-L\d)\s+(.+)$/);
  return m ? { name: m[1], rest: m[2] } : { name, rest: "" };
}

export interface Places {
  spots: Spot[];
  /** The place and the area a thing is in; null for one in a ship that is
   *  nowhere. */
  of: (n: Node) => { spot: Spot; area: Area } | null;
}

export function placesOf(tree: Tree, sky: Heavens = DARK): Places {
  const spots = new Map<string, Spot>();
  const areas = new Map<PlaceNode, { spot: Spot; area: Area }>();
  for (const node of tree.byId.values()) {
    if (node.type !== "place" || !node.place || !node.area) continue;
    const p = node.place;
    const placed = node.area === "storage" || node.area === "hangar" || node.area === "adrift";
    const id = placed ? `s:${p.key || [p.name, ...p.parents].join("/")}` : node.id;
    let spot = spots.get(id);
    if (!spot) {
      // A planet itself is the place of what was left in space there.
      const adrift = node.area === "adrift";
      const [moon, planet] = adrift
        ? p.parents.length > 1
          ? [p.name, p.parents.at(-2)!]
          : ["", p.name]
        : [p.parents.length > 2 ? p.parents[0] : "", p.parents.length > 1 ? p.parents.at(-2)! : ""];
      const system = placed ? (p.parents.at(-1) ?? "") : "";
      spot = {
        id,
        ...(adrift ? { name: `Space near ${p.name}`, rest: "" } : node.area === "carried" ? { name: "On you", rest: "" } : shortPlace(p.name)),
        system,
        planet: planet || (system && sky.of(p.key)?.planet) || "",
        moon,
        key: placed ? p.key : "",
        areas: [],
      };
      spots.set(id, spot);
    }
    const area: Area = { id: node.id, name: AREA_NAME[node.area] ?? "", kind: node.area };
    spot.areas.push(area);
    areas.set(node, { spot, area });
  }
  for (const s of spots.values()) s.areas.sort((a, b) => Number(a.kind === "hangar") - Number(b.kind === "hangar"));
  return {
    spots: [...spots.values()],
    of: (n) => {
      const a = areaOf(n);
      return (a && areas.get(a)) ?? null;
    },
  };
}

/** A picked place, or one area of it; "" is everywhere. */
export const isAt = (at: string, where: { spot: Spot; area: Area } | null): boolean => !at || (!!where && (where.spot.id === at || where.area.id === at));
export function pickedPlace(spots: Spot[], at: string): { spot: Spot; area: Area | null } | null {
  for (const spot of spots) {
    if (spot.id === at) return { spot, area: null };
    const area = spot.areas.find((a) => a.id === at);
    if (area) return { spot, area };
  }
  return null;
}
/** "at Lorville", "in your Lorville hangar", "on you". */
export function atText({ spot, area }: { spot: Spot; area: Area | null }): string {
  const kind = spot.areas[0]?.kind;
  if (kind === "carried") return "on you";
  if (kind === "none") return "there";
  if (kind === "adrift") return `in s${spot.name.slice(1)}`;
  return area?.kind === "hangar" ? `in your ${spot.name} hangar` : `at ${spot.name}`;
}

export interface Column {
  /** A planet, "" for the places at none. */
  name: string;
  spots: Spot[];
}
export interface System {
  name: string;
  columns: Column[];
}

/** A planet's places as one meets them: its city, its stations, its Lagrange
 *  points by number, what is on the ground, what was left in space. */
function rank(s: Spot, sky: Heavens): number {
  if (s.areas.some((a) => a.kind === "adrift")) return 9;
  if (/^[A-Z]{3}-L\d$/.test(s.name)) return 3;
  switch (sky.of(s.key)?.kind) {
    case "city":
      return 0;
    case "outpost":
      return 5;
    case "gateway":
      return 4;
    default:
      return s.moon ? 2 : 1;
  }
}
const at = (list: string[], x: string) => (list.includes(x) ? list.indexOf(x) : 99);

/** The places on the map, a system at a time with a column for each planet. */
export function bySystem(spots: Spot[], sky: Heavens = DARK): System[] {
  const systems = new Map<string, Map<string, Spot[]>>();
  for (const s of spots) {
    if (!s.system) continue;
    const planets = systems.get(s.system) ?? new Map<string, Spot[]>();
    planets.set(s.planet, [...(planets.get(s.planet) ?? []), s]);
    systems.set(s.system, planets);
  }
  return [...systems]
    .sort(([a], [b]) => at(sky.systems, a) - at(sky.systems, b) || a.localeCompare(b))
    .map(([name, planets]) => ({
      name,
      columns: [...planets]
        .sort(([a], [b]) => Number(!a) - Number(!b) || at(sky.planets(name), a) - at(sky.planets(name), b) || a.localeCompare(b))
        .map(([planet, list]) => ({
          name: planet,
          spots: list.sort((a, b) => rank(a, sky) - rank(b, sky) || a.name.localeCompare(b.name, "en", { numeric: true })),
        })),
    }));
}

/** Every word is in its name, its planet or its system. */
export function findSpots(spots: Spot[], q: string): Spot[] {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  return spots.filter((s) => {
    const text = `${s.name} ${s.rest} ${s.moon} ${s.planet} ${s.system}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}
