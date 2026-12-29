// The star map as the Map page works with it: bodies and places are one kind
// of thing (a node), each knows what it circles, and systems are joined by
// their gateways. Positions are Gm from the star; an offset is Gm from the
// body a node is at.

import type { OutpostKind, StarBody, StarKind, StarMap, StarPlace } from "$lib/bindings";
import { len, sub, type Vec } from "./vec";

/** `marker`: one of a globe's six orbital markers, which only the drawing makes. */
export type NodeKind = "planet" | "moon" | "marker" | StarKind;

export interface Node {
  id: string;
  name: string;
  kind: NodeKind;
  system: string;
  pos: Vec;
  /** The body it is at, or the planet it circles. */
  up: string | null;
  off: Vec | null;
  /** km; 0 for a place. */
  radius: number;
  air: boolean;
  /** How long its day is, hours; `null`: it does not turn, or is a place. */
  day: number | null;
  /** Its colour's token. */
  hue: string;
  outpost: OutpostKind | null;
  /** The Lagrange or jump point it stands at. */
  point: string | null;
  /** The planet its Lagrange point belongs to. */
  around: string | null;
  refinery: boolean;
  /** Its floor plans. */
  maps: string[];
  /** One can look around it in 3D. */
  outside: boolean;
  /** Several places drawn as one. */
  group: Node[] | null;
}

export interface System {
  name: string;
  nodes: Map<string, Node>;
  bodies: Node[];
  places: Node[];
  /** From the star out. */
  planets: Node[];
  /** What is at or circles a body. */
  kids: Map<string, Node[]>;
  /** Places at no body. */
  free: Node[];
}

export interface Atlas {
  systems: Map<string, System>;
  nodes: Map<string, Node>;
  /** Ways out of a system: from here, to there. */
  gates: [Node, Node][];
}

export const isBody = (n: Node): boolean => n.kind === "planet" || n.kind === "moon";
export const isMoon = (n: Node): boolean => n.kind === "moon";

/** Each planet keeps one colour, near what it looks like; its moons take it. */
const HUE: Record<string, string> = {
  stanton1: "--hue-sand",
  stanton2: "--hue-apricot",
  stanton3: "--hue-rose",
  stanton4: "--hue-sky",
  pyro1: "--hue-sand",
  pyro2: "--hue-apricot",
  pyro3: "--hue-teal",
  pyro4: "--hue-sand",
  pyro5: "--hue-apricot",
  pyro6: "--hue-sky",
};
const hueOf = (code: string) => HUE[code.replace(/[a-z]$/, "")] ?? "--hue-sky";

const plain = { outpost: null, point: null, around: null, refinery: false, maps: [], outside: false, group: null };

const bodyNode = (b: StarBody, system: string): Node => ({
  ...plain,
  id: b.id,
  name: b.name,
  kind: b.moonOf ? "moon" : "planet",
  system,
  pos: b.position,
  up: b.moonOf,
  off: null,
  radius: b.radius,
  air: b.air,
  day: b.day,
  hue: hueOf(b.code),
});
const placeNode = (p: StarPlace, system: string): Node => ({
  id: p.id,
  name: p.name,
  kind: p.kind,
  system,
  pos: p.position,
  up: p.at,
  off: p.offset && [p.offset[0] / 1e6, p.offset[1] / 1e6, p.offset[2] / 1e6],
  radius: 0,
  air: false,
  day: null,
  hue: p.kind === "gateway" ? "--hue-teal" : "--text-dim",
  outpost: p.outpost,
  point: p.point,
  around: p.around,
  refinery: p.refinery,
  maps: p.maps,
  outside: p.outside,
  group: null,
});

export function atlasOf(map: StarMap): Atlas {
  const systems = new Map<string, System>();
  const all = new Map<string, Node>();
  for (const s of map.systems) {
    const bodies = s.bodies.map((b) => bodyNode(b, s.name));
    const places = s.places.map((p) => placeNode(p, s.name));
    const nodes = new Map([...bodies, ...places].map((n) => [n.id, n]));
    const kids = new Map<string, Node[]>();
    for (const n of nodes.values()) {
      all.set(n.id, n);
      const up = n.up && nodes.get(n.up);
      if (!up) {
        n.up = null;
        continue;
      }
      n.off ??= sub(n.pos, up.pos);
      kids.set(up.id, [...(kids.get(up.id) ?? []), n]);
    }
    systems.set(s.name, {
      name: s.name,
      nodes,
      bodies,
      places,
      kids,
      planets: bodies.filter((b) => !b.up).sort((a, b) => len(a.pos) - len(b.pos)),
      free: places.filter((p) => !p.up),
    });
  }
  const gates = map.links.flatMap(([a, b]) => {
    const [from, to] = [all.get(a), all.get(b)];
    return from && to ? [[from, to] as [Node, Node]] : [];
  });
  return { systems, nodes: all, gates };
}

export const systemOf = (atlas: Atlas, n: Node): System => atlas.systems.get(n.system)!;
export const upOf = (atlas: Atlas, n: Node): Node | null => (n.up && atlas.nodes.get(n.up)) || null;
export const moonsOf = (s: System, body: Node): Node[] => (s.kids.get(body.id) ?? []).filter(isMoon);
export const outpostsOf = (s: System, body: Node): Node[] => (s.kids.get(body.id) ?? []).filter((k) => k.kind === "outpost");

/** The shortest way between two places, with the gateways on it. */
export function way(atlas: Atlas, a: Node, b: Node): { stops: Node[]; gm: number } | null {
  let best: { stops: Node[]; gm: number } | null = null;
  const go = (at: Node, stops: Node[], gm: number, seen: string[]) => {
    if (best && gm >= best.gm) return;
    if (at.system === b.system) {
      const whole = gm + len(sub(at.pos, b.pos));
      if (!best || whole < best.gm) best = { stops: [...stops, b], gm: whole };
      return;
    }
    for (const [from, to] of atlas.gates) {
      if (from.system !== at.system || seen.includes(to.system)) continue;
      go(to, [...stops, from, to], gm + len(sub(at.pos, from.pos)), [...seen, to.system]);
    }
  };
  go(a, [a], 0, [a.system]);
  return best;
}
export const gap = (atlas: Atlas, a: Node, b: Node): number | null => (a.id === b.id ? 0 : (way(atlas, a, b)?.gm ?? null));

/** What a map calls it: a rest stop goes by its Lagrange point's name when
 *  its own begins with it ("CRU-L1 Ambitious Dream Station"), else by its own
 *  ("Checkmate"). */
export const shortName = (n: Node): string =>
  n.point && n.name.replace("-", " ").startsWith(n.point) ? n.point : n.name;
/** What the short name leaves out. */
export const restName = (n: Node): string => {
  if (n.kind === "gateway" || !n.point) return "";
  return shortName(n) === n.point ? (n.name === n.point ? "" : n.name) : n.point;
};
/** The planet a place at L1 or L2 is right next to. From the whole system both
 *  lie on the planet's symbol; L3 to L5 are as far off as the star. */
export function nextTo(s: System, n: Node): Node | null {
  const p = n.up || !n.around ? undefined : s.nodes.get(n.around);
  return p && close(n, p) ? p : null;
}
const close = (n: Node, p: Node) => len(sub(n.pos, p.pos)) < len(p.pos) * 0.2;
/** The same, and for a station at no point the planet it is close to. */
export const nearTo = (s: System, n: Node): Node | null => nextTo(s, n) ?? (n.kind === "station" && !n.up && !n.around ? (s.planets.find((p) => close(n, p)) ?? null) : null);
/** At a Lagrange point, with a station or without. */
export const isRestStop = (n: Node): boolean => n.kind === "station" && !!n.point;

const num = (v: number) => v.toLocaleString("en-US");
/** A distance that reads well: Gm, below 1 Gm in km. */
export function gm(d: number): string {
  if (d >= 10) return `${num(Math.round(d))} Gm`;
  if (d >= 0.95) return `${d.toFixed(1)} Gm`;
  const km = d * 1e6;
  return `${num(km > 1000 ? Math.round(km / 1000) * 1000 : Math.round(km))} km`;
}
export const km = (d: number): string => `${d < 10 ? d.toFixed(1) : num(Math.round(d))} km`;

/** The orbital markers in a body's own frame: north, south, the four sides. */
export const MARKERS: Vec[] = [
  [0, 0, 1],
  [0, 0, -1],
  [0, 1, 0],
  [0, -1, 0],
  [1, 0, 0],
  [-1, 0, 0],
];
/** The one a spot is closest to: OM-1 to OM-6. */
export function nearestMarker(off: Vec): string {
  const [i] = MARKERS.map((m, i): [number, number] => [i, m[0] * off[0] + m[1] * off[1] + m[2] * off[2]]).sort((a, b) => b[1] - a[1])[0];
  return `OM-${i + 1}`;
}
