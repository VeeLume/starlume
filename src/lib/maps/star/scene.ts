// What of a system is in the picture, and where: positions, symbols that
// make room for each other, names on the first free side. No drawing here
// (sky.ts paints it, StarStage puts the buttons on it), so it can be tested.
//
// A body is drawn at its true size once that is bigger than its symbol. What
// circles it is pushed out by the difference, so nothing hides in a symbol.

import type { OutpostKind } from "$lib/bindings";
import { MARKERS, gm, isBody, isMoon, nextTo, shortName, upOf, type Atlas, type Node, type System } from "./atlas";
import { EYE, NEAR, drawnSize, inSight, rimOf, seenFrom, trueSize, turner, type View } from "./camera";
import { rocksOf } from "./glyphs";
import type { Way } from "./flight";
import type { Mark } from "./layers";
import { add, len, lerp, ramp, sub, unit, type Vec } from "./vec";

export type Box = [number, number, number, number];
export type Spot = { x: number; y: number; z: number };
export type Line = [number, number, number, number];

/** A node in the picture. `z` grows away from us. */
export interface Dot extends Spot {
  node: Node;
  alpha: number;
  /** A body's radius, px. */
  r: number;
  /** It is farther out than the picture shows: that way, and how far from its
   *  middle the arrow is, px. */
  out?: { to: [number, number]; reach: number };
}
export interface Tag {
  layer: Mark["layer"];
  text: string;
  icon: boolean;
  /** Instead of the layer's own; several services share a tag. */
  paths?: string[];
  /** From the first one, px. */
  left: number;
}
export type Side = "r" | "l" | "b" | "t";
/** Where a place's tags are: at one of its corners, or straight beside it. */
export type Corner = "tr" | "br" | "tl" | "bl" | Side;
/** The button and the name on a dot. */
export interface Label {
  id: string;
  node: Node;
  x: number;
  y: number;
  /** Half the button's size, px. */
  half: number;
  name: string;
  /** A second line: which stop of a trip it stands for, or how far off it is. */
  note: string;
  /** Waits at the edge of the picture. */
  away: boolean;
  title: string;
  /** Planets 1, what matters in a system 2, the rest 3, numbers 4. */
  weight: 1 | 2 | 3 | 4;
  /** Something to do is there: its name stands out. */
  lit: boolean;
  /** `null`: under the cursor only. */
  side: Side | null;
  /** From the button's edge to the name, px. */
  gap: number;
  /** Where the tags sit, from the button's corner, px. */
  badge: [number, number];
  corner: Corner | null;
  tags: Tag[];
  /** The places the tags stand for. */
  of: Node[];
  /** What lies over what. */
  layer: number;
}
export interface Scene {
  system: System;
  view: View;
  w: number;
  h: number;
  /** Far things first. */
  dots: Dot[];
  labels: Label[];
  /** Into the picture, px. */
  project: (p: Vec) => Spot;
  /** The body seen as a globe. */
  globe: Node | null;
  down: Down | null;
  /** Where a node is drawn, Gm: pushed out where its body's symbol is. */
  place: (n: Node) => Vec;
  /** 1 while the system is seen from far, 0 at a planet; and the reverse. */
  far: number;
  close: number;
  /** A station beside the symbol of the body it circles low. */
  docks: { line: Line; alpha: number }[];
  /** From a place down to the system's plane. */
  lifts: Line[];
  /** From a station to the ground below it. */
  drops: Line[];
  legs: Line[];
  /** Where something is there for you. */
  glows: { x: number; y: number; r: number; hue: string; strong: boolean }[];
  /** The ways one went before, how often and how long ago. */
  trail: { line: Line; times: number; ago: number }[];
  /** The places one was at. */
  haunts: { x: number; y: number; r: number }[];
}

export interface Wish {
  atlas: Atlas;
  system: System;
  view: View;
  w: number;
  h: number;
  /** The middle of the free part of the picture. */
  middle: [number, number];
  sel: string;
  /** Only this kind of outpost. */
  kind: OutpostKind | "";
  /** A group's places, drawn one by one. */
  keep: Set<string> | null;
  marks: Map<string, Mark[]>;
  legs: [Node, Node][];
  /** The jump the ship is on, from where to where: names keep off it. */
  course?: [Vec, Vec] | null;
  /** The place the ship is at: it is drawn below, and no name is there. */
  ship?: Node | null;
  /** What glows, by place: in which hue, and how much. The first counts
   *  where several share one symbol. */
  glows?: { id: string; hue: string; strong: boolean }[];
  /** The ways one went before: lines without a direction. */
  went?: Way[];
  /** How often one was at a place. */
  been?: ReadonlyMap<string, number>;
  /** Panels names keep clear of. */
  blocked: Box[];
  /** Where what is farther out waits. */
  edge: Box;
  /** The side each name had in the picture before: it stays there, and stays
   *  shown, while it can. */
  sides?: Map<string, Side>;
  /** The same for the tags. */
  corners?: Map<string, Corner>;
  /** Down at a place of this body: how much the mark of the place itself
   *  still shows, and what else there is. */
  down?: Down | null;
}
export interface Down {
  id: string;
  body: Node;
  own: number;
  others: number;
}

/** A globe: big enough for its ground, its grid and what stands on it. */
export const GLOBE = 60;
/** Farther from its body than this a base is in a belt, not at the body (Gm). */
const BELT = 0.004;

const RANK: Record<Node["kind"], number> = { planet: 1, gateway: 2, city: 3, moon: 4, station: 5, marker: 6, lagrange: 7, outpost: 8, array: 9, rock: 10 };

export function sceneOf(o: Wish): Scene {
  const { atlas, system, view, w, h, sel } = o;
  const { s } = view;
  const [cx, cy] = o.middle;
  const turn = turner(view);
  const zoom = Math.log10(s);
  const far = 1 - ramp(zoom, 1.6, 2.4);
  const close = ramp(zoom, 2.2, 2.9);

  const project = (p: Vec): Spot => {
    const v = turn(sub(p, view.c));
    const z = v[2] * s;
    const k = EYE / (EYE + Math.max(z, -NEAR));
    return { x: cx + v[0] * s * k, y: cy - v[1] * s * k, z };
  };
  const inside = (q: Spot, m: number) => q.x > -m && q.x < w + m && q.y > -m && q.y < h + m;

  const placed = new Map<string, Vec>();
  const place = (n: Node): Vec => {
    let at = placed.get(n.id);
    if (!at) {
      const up = n.up ? system.nodes.get(n.up) : undefined;
      if (up && n.off) {
        const d = len(n.off) || 1e-9;
        const push = Math.max(0, drawnSize(up, s) - trueSize(up, s)) / s;
        at = add(place(up), n.off, (d + push) / d);
      } else at = n.pos;
      placed.set(n.id, at);
    }
    return at;
  };

  // ── Who is in the picture ─────────────────────────────────────────────────
  const down = o.down ?? null;
  const globe =
    down?.body ??
    system.bodies.find((b) => {
      if (drawnSize(b, s) <= GLOBE) return false;
      const q = project(place(b));
      return Math.abs(q.z) < EYE * 0.9 && inside(q, drawnSize(b, s));
    }) ?? null;

  /** How far a node has faded in at this zoom. */
  const presence = (n: Node, host: Node | null): number => {
    if (o.keep?.has(n.id)) return 1;
    if (isMoon(n)) return close;
    if (!host) return n.kind === "rock" && !o.keep ? far : 1;
    const ground = ramp(trueSize(host, s), 60, 130);
    if (n.kind === "outpost") return o.kind && o.kind !== n.outpost && sel !== n.id ? 0 : ground;
    if (n.kind === "array") return ground;
    if (n.kind === "rock" && len(n.off!) > BELT) return close * (1 - ground);
    return close;
  };

  const axes = seenFrom(view);
  /** A body's edge as it is seen. */
  const rim = (b: Node) => {
    const e = rimOf(axes(place(b)), drawnSize(b, s));
    return { x: cx + e.x, y: cy - e.y, r: e.r };
  };

  const seen = new Map<string, Dot>();
  for (const n of system.nodes.values()) {
    const host = n.up ? system.nodes.get(n.up)! : null;
    let alpha = presence(n, host) * (!down || n === down.body ? 1 : n.id === down.id ? down.own : down.others);
    if (alpha < 0.04) continue;
    const body = isBody(n);
    const q = project(place(n));
    if (!inside(q, body ? drawnSize(n, s) + 20 : n.kind === "gateway" ? 600 : 10)) continue;
    // Another body far in front or behind has no place in a close view, and
    // close to the ground only what belongs to it.
    if (body && n !== down?.body && (q.z > EYE * 2 || q.z < -EYE * 0.9)) continue;
    if (globe && !body && n.up !== globe.id) continue;
    if (host) {
      const p = project(place(host));
      const big = drawnSize(host, s) > GLOBE;
      const { x, y, r } = big ? rim(host) : { ...p, r: drawnSize(host, s) };
      const d = Math.hypot(q.x - x, q.y - y);
      const ground = n.kind === "outpost" || n.kind === "city";
      if (big && ground) {
        const ball = axes(place(host));
        if (!inSight(ball, sub(axes(place(n)), ball))) continue;
      } else if (q.z > p.z + (ground ? 0 : 1) && d < r && (big || n.kind === "outpost")) continue;
      if (n.kind === "outpost") alpha *= 1 - 0.6 * ramp(d / r, 0.9, 1);
    }
    seen.set(n.id, { ...q, node: n, alpha, r: body ? drawnSize(n, s) : 0 });
  }

  // ── Making room ───────────────────────────────────────────────────────────
  // Two planets on one spot (Pyro IV and V): the smaller one steps aside.
  for (const p of system.planets) {
    for (const b of system.planets) {
      const [q, big] = [seen.get(p.id), seen.get(b.id)];
      if (q && big && p !== b && p.radius <= b.radius && big.r <= GLOBE) aside(q, big, big.r + q.r + 5);
    }
  }

  // A station in low orbit would sit inside its body's symbol. It docks
  // beside it instead, on the side it is really on.
  const docks: Scene["docks"] = [];
  const docked = new Map<Dot, Dot[]>();
  for (const q of seen.values()) {
    const host = q.node.up ? seen.get(q.node.up) : undefined;
    if (!host || host.r > GLOBE || isMoon(q.node) || (q.node.kind === "rock" && len(q.node.off!) > BELT)) continue;
    if (Math.hypot(q.x - host.x, q.y - host.y) < host.r + 18) docked.set(host, [...(docked.get(host) ?? []), q]);
  }
  for (const [host, list] of docked) {
    const d = host.r + 17;
    const around = list.map((q) => ({ q, t: Math.atan2(q.y - host.y, q.x - host.x || 1e-6) })).sort((a, b) => a.t - b.t);
    around.forEach((a, i) => {
      if (i) a.t = Math.max(a.t, around[i - 1].t + 21 / d);
      const [c, n] = [Math.cos(a.t), Math.sin(a.t)];
      a.q.x = host.x + c * d;
      a.q.y = host.y + n * d;
      docks.push({ line: [host.x + c * host.r, host.y + n * host.r, a.q.x - c * 8, a.q.y - n * 8], alpha: a.q.alpha });
    });
  }

  // A station right over a city, seen on the globe: both stay in sight.
  if (globe) {
    for (const q of seen.values()) {
      if (q.node.kind !== "station") continue;
      for (const c of seen.values()) if (c.node.kind === "city") aside(q, c, 25);
    }
  }

  /** What a node is drawn as when it is not itself in the picture. */
  const folded = new Map<string, Node>();
  // What would overlap becomes one mark with a count; picking it opens it.
  const fold = (kind: Node["kind"], within: number, room: number, order: (a: Dot, b: Dot) => number) => {
    const heaps: { x: number; y: number; dots: Dot[] }[] = [];
    for (const q of [...seen.values()].filter((q) => q.node.kind === kind).sort(order)) {
      // A trip's stops stay apart; other marks add up on the heap.
      if (sel === q.node.id || down?.id === q.node.id || o.marks.get(q.node.id)?.some((m) => m.stop)) continue;
      const heap = heaps.find((c) => c.dots[0].node.up === q.node.up && Math.hypot(c.x - q.x, c.y - q.y) < within);
      if (!heap) {
        heaps.push({ x: q.x, y: q.y, dots: [q] });
        continue;
      }
      heap.dots.push(q);
      heap.x += (q.x - heap.x) / heap.dots.length;
      heap.y += (q.y - heap.y) / heap.dots.length;
    }
    for (const heap of heaps) {
      if (room) {
        for (const b of seen.values()) {
          if (b.node.kind !== "rock" && b.r <= GLOBE) aside(heap, b, b.r + room);
        }
      }
      const [first] = heap.dots;
      if (heap.dots.length === 1) {
        first.x = heap.x;
        first.y = heap.y;
        continue;
      }
      const nodes = heap.dots.map((q) => q.node);
      const id = `heap-${first.node.id}`;
      const outpost = nodes.every((n) => n.outpost === first.node.outpost) ? first.node.outpost : "camp";
      const node: Node = { ...first.node, id, name: String(nodes.length), outpost, maps: [], refinery: false, group: nodes };
      for (const n of nodes) {
        seen.delete(n.id);
        folded.set(n.id, node);
      }
      seen.set(id, {
        node,
        x: heap.x,
        y: heap.y,
        z: first.z,
        alpha: Math.max(...heap.dots.map((q) => q.alpha)),
        r: 0,
      });
    }
  };
  fold("rock", o.keep ? 12 : 30, 16, (a, b) => a.x - b.x);
  fold("outpost", 17, 0, (a, b) => a.y - b.y);

  // L1, L2 and the like sit inside a planet's symbol from this far: they
  // wait for the zoom and hand their marks to the planet. A picked one steps
  // aside.
  for (const n of system.free) {
    const q = seen.get(n.id);
    if (!q || n.kind === "rock") continue;
    for (const p of system.planets) {
      const b = seen.get(p.id);
      if (!b || Math.hypot(q.x - b.x, q.y - b.y) >= b.r + 24) continue;
      if (sel === n.id) aside(q, b, b.r + 24);
      else {
        seen.delete(n.id);
        folded.set(n.id, p);
      }
    }
  }

  const lifts: Line[] = [];
  if (far > 0.02) {
    for (const n of system.free) {
      const q = seen.get(n.id);
      if (!q || n.kind === "rock" || Math.abs(n.pos[2]) < 1.5) continue;
      const foot = project([n.pos[0], n.pos[1], 0]);
      lifts.push([foot.x, foot.y, q.x, q.y]);
    }
  }

  // From its moons a planet's L1 and L2 are ten times farther out. They wait
  // at the edge, on the side they are on, so a mark the planet carried for
  // them does not vanish on the way in. A globe is about its ground: none.
  const [left, top, right, bottom] = o.edge;
  const framed = (q: { x: number; y: number }) => q.x >= left && q.x <= right && q.y >= top && q.y <= bottom;
  for (const n of globe ? [] : system.free) {
    const planet = folded.has(n.id) ? null : nextTo(system, n);
    const host = planet && seen.get(planet.id);
    if (!host || !framed(host) || (n.kind !== "station" && !o.marks.has(n.id))) continue;
    const q = project(n.pos);
    if (framed(q)) continue;
    const [dx, dy] = [q.x - cx || 1e-6, q.y - cy || 1e-6];
    const k = Math.min((dx > 0 ? right - cx : cx - left) / Math.abs(dx), (dy > 0 ? bottom - cy : cy - top) / Math.abs(dy));
    const d = Math.hypot(dx, dy);
    seen.set(n.id, { node: n, x: cx + dx * k, y: cy + dy * k, z: 0, alpha: 1, r: 0, out: { to: [dx / d, dy / d], reach: 21 } });
  }

  // The six orbital markers, where players line up a landing.
  if (globe) {
    const q = seen.get(globe.id);
    const c = place(globe);
    const edge = rim(globe);
    if (q && (down?.others ?? 1) > 0.9) {
      MARKERS.forEach((m, i) => {
        const p = project(add(c, m, (globe.radius / 1e6) * 1.428));
        const behind = p.z > q.z;
        if (!inside(p, -14) || (behind && Math.hypot(p.x - edge.x, p.y - edge.y) < edge.r + 8)) return;
        const id = `OM-${i + 1}`;
        const node: Node = { ...globe, id, name: id, kind: "marker", up: globe.id, off: m, radius: 0, maps: [] };
        seen.set(id, { ...p, node, alpha: behind ? 0.45 : 0.9, r: 0 });
      });
    }
  }

  const drops: Line[] = [];
  for (const q of seen.values()) {
    const n = q.node;
    const host = n.up ? seen.get(n.up) : undefined;
    if (!host || host.r <= GLOBE || n.group || isBody(n) || n.kind === "outpost" || n.kind === "city" || n.kind === "marker" || !inside(q, -6)) continue;
    const foot = project(add(place(host.node), unit(n.off!), host.node.radius / 1e6));
    if (Math.hypot(foot.x - q.x, foot.y - q.y) > 12) drops.push([foot.x, foot.y, q.x, q.y]);
  }

  // ── The trip and the marks ────────────────────────────────────────────────
  /** What stands for a node in the picture: itself, or what it is folded into. */
  const stands = (n: Node): Dot | null => {
    for (let x: Node | null = n; x; x = folded.get(x.id) ?? upOf(atlas, x)) {
      const q = seen.get(x.id);
      if (q) return q;
    }
    return null;
  };
  const wayOf = (a: Node, b: Node): Line[] => {
    const [p, q] = [stands(a), stands(b)];
    if (!p || !q || p === q) return [];
    const d = Math.hypot(q.x - p.x, q.y - p.y);
    if (d < p.r + q.r + 26) return [];
    const [ux, uy] = [(q.x - p.x) / d, (q.y - p.y) / d];
    return [[p.x + ux * (p.r + 9), p.y + uy * (p.r + 9), q.x - ux * (q.r + 9), q.y - uy * (q.r + 9)]];
  };
  const legs = o.legs.flatMap(([a, b]) => wayOf(a, b));
  // On a globe the flown ways are there themselves.
  const trail = (globe ? [] : (o.went ?? [])).flatMap(({ a, b, times, ago }) => wayOf(a, b).map((line) => ({ line, times, ago })));
  const marks = new Map<string, (Mark & { of: Node })[]>();
  for (const [id, list] of o.marks) {
    const n = atlas.nodes.get(id);
    const q = n?.system === system.name ? stands(n) : null;
    // On a globe, what is behind or around it has no spot to show at; only a
    // trip still says there is a stop.
    if (n && q && globe && q.node.id === globe.id && n !== globe && !list.some((m) => m.stop)) continue;
    if (n && q) marks.set(q.node.id, [...(marks.get(q.node.id) ?? []), ...list.map((m) => ({ ...m, of: n }))]);
  }

  const dots = [...seen.values()];
  // An arrow to the right points on from behind the marks.
  for (const q of dots) {
    const wide = q.out && q.out.to[0] > 0.6 && widthOf(tagsOf(marks.get(q.node.id) ?? []));
    if (q.out && wide) q.out.reach = (cornerOf(q, sel) + wide + 5) / q.out.to[0];
  }
  const lit = new Map<Dot, Scene["glows"][number]>();
  for (const g of o.glows ?? []) {
    const n = system.nodes.get(g.id);
    const q = n && standIn(dots, system, n);
    if (q && q.r <= GLOBE && !lit.has(q)) lit.set(q, { x: q.x, y: q.y, r: Math.max(30, q.r + 24), hue: g.hue, strong: g.strong });
  }
  const glows = [...lit.values()];
  const often = new Map<Dot, number>();
  for (const [id, times] of o.been ?? []) {
    const n = system.nodes.get(id);
    const q = n && stands(n);
    if (q && q.r <= GLOBE) often.set(q, (often.get(q) ?? 0) + times);
  }
  const haunts = [...often].map(([q, times]) => ({ x: q.x, y: q.y, r: q.r + Math.min(9 + 6 * Math.sqrt(times), 36) }));
  const scene = { system, view, w, h, project, place, globe, down, far, close, docks, lifts, drops, legs, glows, haunts, trail };
  const course = (o.course && !globe ? [o.course.map((p) => project(p))] : []).map(([a, b]): Line => [a.x, a.y, b.x, b.y]);
  const labels = labelsOf(o, dots, lit, marks, [...legs, ...course], far > 0.02 ? project([0, 0, 0]) : null);
  return { ...scene, dots: dots.sort((a, b) => b.z - a.z), labels };
}

/** Pushed away from `b` until it is at least `min` px off. */
function aside(q: { x: number; y: number }, b: Spot, min: number): void {
  const [dx, dy] = [q.x - b.x, q.y - b.y];
  const d = Math.hypot(dx, dy) || 1;
  if (d >= min) return;
  q.x = b.x + (dx / d) * min;
  q.y = b.y + (dy / d) * min;
}

/** So many symbols fit in a tag; what is left is a number. */
const FIT = 5;
/** One tag per layer and one per stop, side by side. */
export function tagsOf(marks: Mark[]): Tag[] {
  const tags: Omit<Tag, "left">[] = [];
  for (const m of marks) {
    if (m.stop) tags.push({ layer: m.layer, text: String(m.stop), icon: false });
    else if (!tags.some((t) => t.layer === m.layer)) {
      const same = marks.filter((x) => x.layer === m.layer);
      const paths = [...new Set(same.flatMap((x) => x.icon ?? []))];
      if (paths.length > 1) {
        // How many places have which is for the panel to say.
        const over = paths.length > FIT ? paths.splice(FIT - 1).length : 0;
        tags.push({ layer: m.layer, text: over ? `+${over}` : "", icon: true, paths });
        continue;
      }
      const text = m.share !== undefined ? `${Math.round(Math.max(...same.map((x) => x.share ?? 0)) * 100)}%` : same.reduce((n, x) => n + (x.count ?? 1), 0);
      const icon = m.layer === "service" || m.layer === "floors" || m.layer === "loot";
      tags.push({ layer: m.layer, text: icon && text === 1 ? "" : String(text), icon, paths: m.icon ? paths : undefined });
    }
  }
  let left = 0;
  return tags.slice(0, 3).map((t) => {
    const tag = { ...t, left };
    left += tagWidth(t) + 2;
    return tag;
  });
}
/** How far a symbol reaches, with its ring when it is picked, px. */
const reachOf = (q: Dot, sel: string) => (isBody(q.node) ? Math.min(q.r, GLOBE) + 1.5 : 11.5) + (q.node.id === sel ? 5 : 0);
/** Where a node's tags start, from its middle: this much aside and up or down. */
const cornerOf = (q: Dot, sel: string) => reachOf(q, sel) * 0.7;
const tagWidth = (t: Pick<Tag, "text" | "icon" | "paths">) => Math.max(18, t.text.length * 6.7 + 10 + (t.icon ? (t.paths?.length ?? 1) * 13 - (t.text ? 1 : 3) : 0));

const widthOf = (tags: Tag[]) => {
  const last = tags.at(-1);
  return last ? last.left + tagWidth(last) : 0;
};
const TALL = 18;
/** How much of `a` lies under `b`, px². */
const shared = (a: Box, b: Box) => Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1]));

interface Strip {
  tags: Tag[];
  box: Box;
  corner: Corner;
}
/** Every node's tags where they hide the least: no symbol, no other tags, no
 *  panel. They stay where they were in the picture before while that is free. */
function stripsOf(o: Wish, order: Dot[], marked: Map<string, Mark[]>, symbols: { box: Box; id: string }[], soft: Set<string>): Map<string, Strip> {
  const strips = new Map<string, Strip>();
  for (const q of order) {
    const { id } = q.node;
    const tags = tagsOf(marked.get(id) ?? []);
    if (!tags.length) continue;
    const wide = widthOf(tags);
    const c = cornerOf(q, o.sel);
    const d = reachOf(q, o.sel) + 2;
    const at = (corner: Corner, x: number, y: number) => ({ corner, box: [q.x + x, q.y + y, q.x + x + wide, q.y + y + TALL] as Box });
    const spots = [
      at("tr", c, -c - TALL),
      at("br", c, c),
      at("tl", -c - wide, -c - TALL),
      at("bl", -c - wide, c),
      at("t", -wide / 2, -d - TALL),
      at("b", -wide / 2, d),
      at("r", d, -TALL / 2),
      at("l", -d - wide, -TALL / 2),
    ];
    const hides = ({ box }: { box: Box }) => {
      const beside = wide * TALL - shared(box, [4, 2, o.w - 4, o.h - 2]);
      const panels = o.blocked.reduce((n, b) => n + shared(box, b), 0);
      const signs = symbols.reduce((n, s) => (s.id === id ? n : n + shared(box, s.box) * (soft.has(s.id) ? 0.5 : 2)), 0);
      const others = [...strips.values()].reduce((n, s) => n + shared(box, s.box), 0);
      return (beside + panels) * 3 + signs + others;
    };
    const was = o.corners?.get(id);
    // At the edge the arrow follows the tags, so these do not look for room.
    let best = spots[0];
    if (!q.out) {
      let least = Infinity;
      for (const s of spots) {
        // A slight touch is better than a tag that jumps while one zooms.
        const cost = s.corner === was ? hides(s) * 0.7 - 40 : hides(s);
        if (cost < least) [best, least] = [s, cost];
      }
    }
    strips.set(id, { tags, ...best });
  }
  return strips;
}

/** What stands for a node in the picture: itself, a heap it is in, or the
 *  body it is at. */
export function standIn(dots: Dot[], system: System, n: Node): Dot | null {
  for (let x: Node | null = n; x; x = (x.up && system.nodes.get(x.up)) || null) {
    const { id } = x;
    const dot = dots.find((d) => !d.out && (d.node.id === id || d.node.group?.some((g) => g.id === id)));
    if (dot) return dot;
  }
  return null;
}
/** How far below a symbol the ship is that is there, px. */
export const underneath = (q: Dot): number => (q.r ? q.r + 22 : 28);

function labelsOf(o: Wish, dots: Dot[], glows: Map<Dot, Scene["glows"][number]>, marked: Map<string, (Mark & { of: Node })[]>, legs: Line[], sun: Spot | null): Label[] {
  const { sel, w, h } = o;
  // A name may cover a base or a bare Lagrange point that has no marks: that
  // one moves.
  const soft = new Set(dots.filter((q) => (q.node.kind === "rock" || q.node.kind === "lagrange") && !marked.has(q.node.id)).map((q) => q.node.id));
  // What has barely faded in takes no room yet.
  const symbols = dots
    .filter((q) => q.r <= GLOBE && q.alpha >= 0.4)
    .map((q) => {
      const r = isBody(q.node) ? q.r + 3 : 8;
      return { box: [q.x - r, q.y - r, q.x + r, q.y + r] as Box, id: q.node.id };
    });
  const order = [...dots].sort(
    (a, b) =>
      Number(b.node.id === sel) - Number(a.node.id === sel) ||
      Number(marked.has(b.node.id)) - Number(marked.has(a.node.id)) ||
      RANK[a.node.kind] - RANK[b.node.kind] ||
      Number(!!o.sides?.has(b.node.id)) - Number(!!o.sides?.has(a.node.id)) ||
      a.z - b.z,
  );
  const strips = stripsOf(o, order, marked, symbols, soft);
  const at = o.ship && standIn(dots, o.system, o.ship);
  const ship = at && at.r <= GLOBE ? [at.x, at.y + underneath(at)] : null;
  const taken: { box: Box; id: string }[] = [
    ...(ship ? [{ box: [ship[0] - 14, ship[1] - 14, ship[0] + 14, ship[1] + 14] as Box, id: "" }] : []),
    ...symbols,
    ...[...strips].map(([id, { box }]) => ({ box, id })),
    ...dots.flatMap(({ x, y, out }) => {
      if (!out) return [];
      const [ax, ay] = [x + out.to[0] * (out.reach - 3), y + out.to[1] * (out.reach - 3)];
      return [{ box: [ax - 6, ay - 6, ax + 6, ay + 6] as Box, id: "" }];
    }),
    ...o.blocked.map((box) => ({ box, id: "" })),
    ...(sun ? [{ box: [sun.x - 15, sun.y - 15, sun.x + 15, sun.y + 15] as Box, id: "" }] : []),
  ];
  const hits = (b: Box, id: string, over: boolean) =>
    taken.some((t) => t.id !== id && !(over && soft.has(t.id)) && b[0] < t.box[2] && b[2] > t.box[0] && b[1] < t.box[3] && b[3] > t.box[1]);
  const crossed = (b: Box) =>
    legs.some(([x0, y0, x1, y1]) => {
      for (let i = 0; i <= 40; i++) {
        const [x, y] = [lerp(x0, x1, i / 40), lerp(y0, y1, i / 40)];
        if (x > b[0] - 2 && x < b[2] + 2 && y > b[1] && y < b[3]) return true;
      }
      return false;
    });

  /** So many outposts get a name before a globe is all text. */
  let named = 16;
  return order.map((q): Label => {
    const n = q.node;
    const marks = marked.get(n.id) ?? [];
    const picked = sel === n.id;
    const body = isBody(n);
    const { kind } = n;
    const heap = n.group?.length ?? 0;
    const name = shortName(n);
    const stop = marks.find((m) => m.stop && m.of.id !== n.id);
    const planet = q.out && nextTo(o.system, n);
    const note = planet ? gm(len(sub(n.pos, planet.pos))) : stop ? shortName(stop.of) : "";
    const weight = heap || kind === "marker" || kind === "array" ? 4 : kind === "planet" ? 1 : kind === "moon" || kind === "city" || kind === "gateway" ? 2 : 3;
    const lit = !!glows.get(q)?.strong;
    const strip = strips.get(n.id);
    const tags = strip?.tags ?? [];

    const r = (picked && !body ? 16 : body ? 8 : kind === "gateway" ? 13 : kind === "outpost" || kind === "rock" || kind === "marker" ? 9 : 11) + q.r;
    const wide = Math.max(name.length * (weight === 1 ? 8 : lit ? 7.4 : 6.9), note.length * 6.6) + 6;
    const high = note ? 32 : 18;
    const quiet =
      q.r > GLOBE ||
      q.alpha < 0.4 ||
      (kind === "rock" && !heap && !picked && !lit && !o.keep?.has(n.id)) ||
      (kind === "array" && !picked) ||
      (kind === "outpost" && !picked && !heap && named-- <= 0);
    /** How far off the name starts on each side: past the tags where they are. */
    const off: Record<Side, number> = { r, l: r, b: r, t: r };
    if (strip) {
      const [x0, y0, x1, y1] = [strip.box[0] - q.x, strip.box[1] - q.y, strip.box[2] - q.x, strip.box[3] - q.y];
      // One line of text fits between the symbol's middle and a tag at a corner.
      const line = note ? high / 2 : 7;
      if (y0 < line && y1 > -line) {
        if (x1 > 0) off.r = Math.max(r, x1 + 7);
        if (x0 < 0) off.l = Math.max(r, 7 - x0);
      }
      if (x0 < wide / 2 && x1 > -wide / 2) {
        if (y1 > 0) off.b = Math.max(r, y1 + 3);
        if (y0 < 0) off.t = Math.max(r, 3 - y0);
      }
    }
    const over = !o.keep && (kind === "planet" || kind === "station" || kind === "city" || kind === "gateway");
    let side: Side | null = null;
    if (!quiet) {
      const sides: [Side, Box][] = [
        ["r", [q.x + off.r, q.y - high / 2, q.x + off.r + wide, q.y + high / 2]],
        ["l", [q.x - off.l - wide, q.y - high / 2, q.x - off.l, q.y + high / 2]],
        ["b", [q.x - wide / 2, q.y + off.b, q.x + wide / 2, q.y + off.b + high]],
        ["t", [q.x - wide / 2, q.y - off.t - high, q.x + wide / 2, q.y - off.t]],
      ];
      const was = o.sides?.get(n.id);
      if (was) sides.sort(([a], [b]) => Number(b === was) - Number(a === was));
      const free = sides.filter(([, b]) => b[0] >= 4 && b[2] <= w - 4 && b[1] >= 2 && b[3] <= h - 2 && !hits(b, n.id, over));
      // Beside a trip's line rather than across it, where there is a choice.
      const best = free.find(([, b]) => !crossed(b)) ?? free[0];
      if (best) {
        const [, b] = best;
        side = best[0];
        taken.push({ box: b, id: `${n.id}*` });
        if (over) {
          for (const x of dots) {
            if (!soft.has(x.node.id) || x.x <= b[0] - 6 || x.x >= b[2] + 6 || x.y <= b[1] - 6 || x.y >= b[3] + 6) continue;
            x.y = x.y < q.y ? b[1] - 8 : b[3] + 8;
            const own = taken.find((t) => t.id === x.node.id);
            if (own) own.box = [own.box[0], x.y - 8, own.box[2], x.y + 8];
          }
        }
      } else if (picked || tags.length) {
        // No room at all: over its neighbours then, but not under a panel.
        const [, b] = sides[0];
        side = b[2] > w - 4 || o.blocked.some((p) => b[2] > p[0] && b[0] < p[2] && b[1] < p[3] && b[3] > p[1]) ? "l" : "r";
      }
    }
    const half = body ? Math.max(12, Math.min(q.r + 4, 260)) : kind === "outpost" || kind === "rock" ? 10 : 12;
    return {
      id: n.id,
      node: n,
      x: q.x,
      y: q.y,
      half,
      name,
      note,
      away: !!q.out,
      lit,
      title: heap ? `${heap} ${kind === "rock" ? rocksOf(n.system).toLowerCase() : "places"}` : n.name,
      weight,
      side,
      gap: off[side ?? "r"] - half,
      badge: strip ? [half + strip.box[0] - q.x, half + strip.box[1] - q.y] : [0, 0],
      corner: strip?.corner ?? null,
      tags,
      of: [...new Set(marks.map((m) => m.of))],
      // A globe lies under what is on it, picked or not.
      layer: q.r > GLOBE ? 1 : picked ? 5 : tags.length ? 4 : body ? 2 : 3,
    };
  });
}

