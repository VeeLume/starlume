// A place's floor plans as the Map page reads them: which floors there are
// and what they are called, and everything worth finding as one list. The
// plans come in centimetres; positions here are metres, y up.

import type { Floor, MapSiteView, PlaceMap } from "$lib/bindings";
import { DOOR_NAME, KINDS, LOOK, type SpotKind } from "./look";

/** Something to find: a printer, a fuse, a door that needs a card. */
export interface Spot {
  /** Names it in the URL; the same as long as the map is. */
  id: string;
  /** Its floor's index in the map. */
  floor: number;
  kind: SpotKind;
  name: string;
  at: [number, number];
  quiet: boolean;
}

/** A floor in the order of the floor list. */
export interface Storey {
  index: number;
  name: string;
  /** Storeys with the same number are connected on foot. */
  part: number;
}

type Shape = Floor["ground"];

const ring = (r: [number, number][]): number => {
  let twice = 0;
  for (let i = 0; i < r.length; i++) {
    const [ax, ay] = r[i];
    const [bx, by] = r[(i + 1) % r.length];
    twice += ax * by - bx * ay;
  }
  return Math.abs(twice);
};

/** Square metres, holes taken out. */
export const area = (shape: Shape): number =>
  shape.reduce((n, s) => n + ring(s[0] ?? []) - s.slice(1).reduce((m, h) => m + ring(h), 0), 0) / 2e4;

/** The floor a map opens on: the one with the most ground. */
export function mainFloor(map: PlaceMap): number {
  let best = 0;
  let most = -1;
  map.floors.forEach((f, i) => {
    const size = area(f.ground);
    if (size > most) [best, most] = [i, size];
  });
  return best;
}

/** The floors as they lie above each other, the top one first, one connected
 *  part after the other. The game names none, so a floor is called by its
 *  height over the main one. */
export function storeys(map: PlaceMap): Storey[] {
  const main = mainFloor(map);
  const zero = map.floors[main]?.z ?? 0;
  const home = map.floors[main]?.part ?? 0;
  const parts = [...new Set(map.floors.map((f) => f.part))].sort(
    (a, b) => Number(b === home) - Number(a === home) || a - b,
  );
  return map.floors
    .map((f, index) => ({ index, part: parts.indexOf(f.part), z: f.z }))
    .sort((a, b) => a.part - b.part || b.z - a.z)
    .map(({ index, part, z }) => ({ index, part, name: index === main ? "Main floor" : level(z - zero) }));
}

function level(rise: number): string {
  const m = Math.round(rise);
  if (m === 0) return "Same height";
  return `${Math.abs(m)} m ${m > 0 ? "up" : "down"}`;
}

/** Everything to find, floor by floor from the top down; what shares a name
 *  is numbered from the north-west on. */
export function spotsOf(map: PlaceMap): Spot[] {
  const out: Spot[] = [];
  for (const { index } of storeys(map)) {
    const f = map.floors[index];
    const here: Spot[] = f.places.map((p, i) => ({
      id: `${index}p${i}`,
      floor: index,
      kind: p.kind,
      name: p.name,
      at: [p.at[0] / 100, p.at[1] / 100],
      quiet: LOOK[p.kind].quiet?.includes(p.name) ?? false,
    }));
    f.doors.forEach((d, i) => {
      if (!d.needs) return;
      const [a, b] = d.line;
      here.push({
        id: `${index}d${i}`,
        floor: index,
        kind: `door_${d.needs}`,
        name: DOOR_NAME[d.needs],
        at: [(a[0] + b[0]) / 200, (a[1] + b[1]) / 200],
        quiet: false,
      });
    });
    here.sort(
      (a, b) =>
        KINDS.indexOf(a.kind) - KINDS.indexOf(b.kind) ||
        a.name.localeCompare(b.name, undefined, { numeric: true }) ||
        a.at[0] - a.at[1] - (b.at[0] - b.at[1]),
    );
    out.push(...here);
  }
  const total = new Map<string, number>();
  for (const s of out) total.set(s.name, (total.get(s.name) ?? 0) + 1);
  const seen = new Map<string, number>();
  for (const s of out) {
    const { name } = s;
    if (s.quiet || total.get(name) === 1) continue;
    const n = (seen.get(name) ?? 0) + 1;
    seen.set(name, n);
    s.name = `${name} ${n}`;
  }
  return out;
}

/** What a tab beside its group's other maps says: the place where they
 *  differ, the part where they do not. */
export function tabName(site: MapSiteView, group: MapSiteView[]): string {
  if (!site.part || group.every((s) => s.name !== site.name || s === site)) return site.name;
  if (group.every((s) => s.name === site.name)) return site.part;
  return group.find((s) => s.name === site.name) === site ? site.name : `${site.name}, ${site.part.toLowerCase()}`;
}

/** Whether every word of `text` is in one of `fields`. */
export function finds(text: string, ...fields: (string | null | undefined)[]): boolean {
  const all = fields.join(" ").toLowerCase();
  return text
    .toLowerCase()
    .split(/\s+/)
    .every((w) => all.includes(w));
}
