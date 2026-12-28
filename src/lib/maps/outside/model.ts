// A place from outside as the page works with it: its shapes out of the bytes
// Rust sends, its marks, and the camera around it. Metres, z up. Pure, so it
// is tested without a screen.

import type { MapSiteView, OutsideSpot, OutsideView, SpotKind, SpotSize } from "$lib/bindings";
import { axesIn, inPlace, into, onBody, type Frame } from "$lib/maps/star/land";
import { clamp, dot, type Vec } from "$lib/maps/star/vec";

/** One shape, and where each of its parts stands (3 x 4, row by row). */
export interface Shape {
  corners: Uint16Array;
  indices: Uint32Array;
  parts: Float32Array;
  low: Vec;
  size: Vec;
}
export interface Outside {
  shapes: Shape[];
  spots: OutsideSpot[];
  middle: Vec;
  radius: number;
  /** Where on a planet or moon; `null`: it stands on no ground. */
  stands: Frame | null;
  /** Where that ground is open. */
  holes: Hole[];
}
/** From a frame into a box whose sides are at -1 and 1, row by row. */
export type Hole = OutsideView["holes"][number];

/** The shapes lie in the bytes one kind after the other: triangles, places of
 *  the parts, corners (`svc_maps::Outside::data`). */
export function outsideOf(view: OutsideView, data: ArrayBuffer): Outside {
  const sum = (of: "indices" | "parts") => view.shapes.reduce((n, s) => n + s[of][1], 0);
  const parts = sum("indices") * 4;
  const corners = parts + sum("parts") * 48;
  return {
    shapes: view.shapes.map((s) => ({
      indices: new Uint32Array(data, s.indices[0] * 4, s.indices[1]),
      parts: new Float32Array(data, parts + s.parts[0] * 48, s.parts[1] * 12),
      corners: new Uint16Array(data, corners + s.corners[0] * 6, s.corners[1] * 3),
      low: s.low,
      size: s.size,
    })),
    spots: view.spots,
    middle: view.middle,
    radius: view.radius,
    stands: view.stands && { at: view.stands.at, axes: axesIn(view.stands.turn.flat()) },
    holes: view.holes,
  };
}

/** A place's hole as another frame on its body sees it. */
export function holeIn(to: Frame, place: Frame, hole: Hole): Hole {
  const from = into(place, to.at, [0, 0, 0]);
  return hole.map(([x, y, z, w]) => [...inPlace(to, onBody(place, [x, y, z])), w + dot([x, y, z], from)]) as Hole;
}

// ── The marks ───────────────────────────────────────────────────────────────

/** Largest first, as one looks for what still fits. */
const SIZES: { size: SpotSize | null; short: string; name: string }[] = [
  { size: "xl", short: "XL", name: "Extra large" },
  { size: "large", short: "L", name: "Large" },
  { size: "medium", short: "M", name: "Medium" },
  { size: "small", short: "S", name: "Small" },
  { size: null, short: "", name: "" },
];
const KINDS: { kind: Exclude<SpotKind, "inside">; one: string; many: string }[] = [
  { kind: "hangar", one: "hangar", many: "hangars" },
  { kind: "pad", one: "landing pad", many: "landing pads" },
  { kind: "docking", one: "docking port", many: "docking ports" },
];

const called = (size: string, what: string) => (size ? `${size} ${what}` : what[0].toUpperCase() + what.slice(1));

export interface OutsideMark {
  id: string;
  kind: SpotKind;
  /** On the mark itself. */
  short: string;
  name: string;
  /** The row of the panel it belongs to: all of one kind and size. */
  row: string;
  at: Vec;
  site: MapSiteView | null;
}
export function marksOf(spots: OutsideSpot[], sites: MapSiteView[]): OutsideMark[] {
  return spots.flatMap((s, i): OutsideMark[] => {
    const site = sites.find((x) => x.id === s.map) ?? null;
    if (s.kind === "inside") return site ? [{ id: `${i}`, kind: s.kind, short: "", name: site.part ?? site.name, row: site.id, at: s.at, site }] : [];
    const size = SIZES.find((x) => x.size === s.size)!;
    const { one } = KINDS.find((k) => k.kind === s.kind)!;
    return [{ id: `${i}`, kind: s.kind, short: size.short, name: called(size.name, one), row: `${s.kind} ${s.size ?? ""}`, at: s.at, site: null }];
  });
}

export interface SpotRow {
  id: string;
  kind: SpotKind;
  short: string;
  name: string;
  n: number;
}
/** What there is to land at: hangars, pads, ports, the largest first. */
export function rowsOf(marks: OutsideMark[]): SpotRow[] {
  return KINDS.flatMap(({ kind, one, many }) =>
    SIZES.flatMap(({ size, short, name }): SpotRow[] => {
      const row = `${kind} ${size ?? ""}`;
      const n = marks.filter((m) => m.row === row).length;
      return n ? [{ id: row, kind, short, name: called(name, n === 1 ? one : many), n }] : [];
    }),
  );
}

// ── The camera ──────────────────────────────────────────────────────────────

/** Looks at `c` from `d` metres away, turned about z and tilted (degrees). */
export interface Orbit {
  c: Vec;
  d: number;
  yaw: number;
  pitch: number;
}
/** How much the camera sees from top to bottom, degrees. */
export const FOV = 32;
const TAN = Math.tan((FOV * Math.PI) / 360);
/** What is free between the legend and the panel, px. */
export interface Free {
  w: number;
  h: number;
}

/** All of it in the free part of the picture. */
export function whole(o: Pick<Outside, "middle" | "radius">, free: Free): Orbit {
  const least = Math.min(free.w, free.h) / free.h;
  return { c: o.middle, d: (o.radius * 0.86) / (TAN * Math.max(0.2, least)), yaw: 35, pitch: 24 };
}
/** Past these one leaves it, or can come no closer. */
export const OUT = 2.2;
const CLOSE = 60;
/** A shelter is as wide as that, so one comes closer to it. */
export const nearest = (o: Pick<Outside, "radius">): number => Math.max(Math.min(CLOSE, o.radius * 0.4), o.radius * 0.02);
/** How far one can tilt it, degrees. */
export const TILTS: [number, number] = [-89, 89];

/** Unit vectors of the picture: right, up, and towards the camera. */
export function axes({ yaw, pitch }: Pick<Orbit, "yaw" | "pitch">): [Vec, Vec, Vec] {
  const [y, p] = [(yaw * Math.PI) / 180, (pitch * Math.PI) / 180];
  const [cy, sy, cp, sp] = [Math.cos(y), Math.sin(y), Math.cos(p), Math.sin(p)];
  return [
    [-sy, cy, 0],
    [-sp * cy, -sp * sy, cp],
    [cp * cy, cp * sy, sp],
  ];
}
/** px per metre at the distance of the middle. */
export const scale = (o: Orbit, h: number): number => h / (2 * TAN * o.d);

/** What the hologram's camera needs to know. */
export interface Look {
  /** m, in the place's frame. */
  eye: Vec;
  /** Unit vectors of the picture: right, up, and towards the camera. */
  axes: [Vec, Vec, Vec];
  /** A thing as wide as it is far away is this wide, px. */
  focal: number;
  /** Where on the canvas it looks at, px. */
  middle: [number, number];
  /** What is closer or farther (m) is not drawn. */
  depth: [number, number];
}
export function lookOf(o: Orbit, h: number, middle: [number, number]): Look {
  const [right, up, towards] = axes(o);
  return { eye: o.c.map((x, i) => x + towards[i] * o.d) as Vec, axes: [right, up, towards], focal: h / (2 * TAN), middle, depth: [5, 200_000] };
}

/** Where a point is in the picture, from its middle in px, y down, and how
 *  far from the camera; `null` behind it. */
export function project(o: Orbit, h: number, at: Vec): { x: number; y: number; far: number } | null {
  const [r, u, f] = axes(o);
  const v: Vec = [at[0] - o.c[0], at[1] - o.c[1], at[2] - o.c[2]];
  const on = (a: Vec) => a[0] * v[0] + a[1] * v[1] + a[2] * v[2];
  const far = o.d - on(f);
  if (far < 1) return null;
  const k = h / (2 * TAN * far);
  return { x: on(r) * k, y: -on(u) * k, far };
}

/** Moved by pixels, never so far that the place is gone. */
export function shifted(o: Orbit, dx: number, dy: number, h: number, place: Pick<Outside, "middle" | "radius">): Orbit {
  const [r, u] = axes(o);
  const k = 1 / scale(o, h);
  const c = o.c.map((x, i) => x - r[i] * dx * k + u[i] * dy * k) as Vec;
  return { ...o, c: within(c, place) };
}
function within(c: Vec, { middle, radius }: Pick<Outside, "middle" | "radius">): Vec {
  const off = c.map((x, i) => x - middle[i]) as Vec;
  const far = Math.hypot(...off);
  return far <= radius ? c : (middle.map((x, i) => x + (off[i] * radius) / far) as Vec);
}
/** Closer by `k`, about what the cursor is at: `aim` keeps its place. */
export function closer(o: Orbit, k: number, aim: Vec | null, most: [number, number]): Orbit {
  const d = clamp(o.d / k, most[0], most[1]);
  if (!aim || k <= 1) return { ...o, d };
  const by = 1 - d / o.d;
  return { ...o, d, c: o.c.map((x, i) => x + (aim[i] - x) * by) as Vec };
}
/** Between two views, `u` from 0 to 1. */
export function between(a: Orbit, b: Orbit, u: number): Orbit {
  const e = u * u * (3 - 2 * u);
  const turn = ((((b.yaw - a.yaw) % 360) + 540) % 360) - 180;
  return {
    c: a.c.map((x, i) => x + (b.c[i] - x) * e) as Vec,
    d: a.d * (b.d / a.d) ** e,
    yaw: a.yaw + turn * e,
    pitch: a.pitch + (b.pitch - a.pitch) * e,
  };
}
/** Close to one mark, seen from the side it lies on. */
export function near(o: Orbit, at: Vec, place: Pick<Outside, "middle" | "radius">): Orbit {
  const [x, y, z] = at.map((v, i) => v - place.middle[i]);
  const flat = Math.hypot(x, y);
  const side = flat > place.radius * 0.05;
  return {
    c: at,
    d: Math.min(o.d, Math.max(Math.min(600, place.radius * 1.5), place.radius * 0.5)),
    yaw: side ? (Math.atan2(y, x) * 180) / Math.PI + 18 : o.yaw,
    pitch: side ? clamp((Math.atan2(z, flat) * 180) / Math.PI + 14, 8, 50) : o.pitch,
  };
}

/** The names that have room: the picked and pointed-at first, then ways in,
 *  then by how close they are. */
export function named(marks: { id: string; x: number; y: number; w: number; rank: number }[]): Set<string> {
  const taken: [number, number, number, number][] = marks.map((m) => [m.x - 11, m.y - 11, m.x + 11, m.y + 11]);
  const out = new Set<string>();
  marks
    .map((m, i) => ({ ...m, i }))
    .sort((a, b) => a.rank - b.rank)
    .forEach((m) => {
      const box: [number, number, number, number] = [m.x + 14, m.y - 9, m.x + 18 + m.w, m.y + 9];
      if (taken.some((t, i) => i !== m.i && t[0] < box[2] && t[2] > box[0] && t[1] < box[3] && t[3] > box[1])) return;
      taken.push(box);
      out.add(m.id);
    });
  return out;
}
