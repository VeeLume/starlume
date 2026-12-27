// Where one is on the star map, and what follows from it: the body in the
// middle, the list beside it, and the way the camera goes from one place to
// the next. Pure, so the page and the stage agree without talking.

import { isBody, isMoon, moonsOf, nextTo, upOf, type Atlas, type Node, type System } from "./atlas";
import { aroundBody, aroundPlaces, facing, turner, wholeSystem, type Size, type View } from "./camera";
import { add, len, sub, turnBetween, type Vec } from "./vec";

/** Places opened together: ones that lie on one spot, or the ones another
 *  page asked for, which can be anywhere in the system. */
export interface Group {
  nodes: Node[];
  /** The body all of them are at. */
  up: string | null;
  /** What another page asked for them for; empty: they lie on one spot. */
  what: string;
}
/** Several places as a group; those of one system only, the first one's. */
export function groupOf(places: Node[], what: string): Group | null {
  if (!places.length) return null;
  const nodes = places.filter((n) => n.system === places[0].system);
  const up = nodes[0].up;
  return { nodes, up: nodes.every((n) => n.up === up) ? up : null, what };
}
export interface At {
  system: string;
  /** The picked body or place; empty: the system. */
  sel: string;
  /** Down at a planet's surface instead of among its moons. */
  globe: boolean;
  /** The list a place was picked from, where it is not its body's: it stays
   *  open while its rows are looked through. */
  list: string;
  group: Group | null;
}
/** Lists that are no body's. */
export const SYSTEM = "system";
export const TRIP = "trip";
export const GROUP = "group";

export const home = (system: string): At => ({ system, sel: "", globe: false, list: "", group: null });
const onGround = (g: Group) => g.nodes[0]?.kind === "outpost";

/** The body in the middle, and whether as a globe; `null`: the system. */
export function focusOf(atlas: Atlas, at: At): { body: Node; globe: boolean } | null {
  const s = atlas.systems.get(at.system);
  if (!s) return null;
  if (at.group && !at.sel) {
    const body = at.group.up && s.nodes.get(at.group.up);
    return body ? { body, globe: onGround(at.group) } : null;
  }
  const n = s.nodes.get(at.sel);
  const body = n && (isBody(n) ? n : upOf(atlas, n));
  if (!n || !body) return null;
  return { body, globe: at.globe || n.kind === "outpost" || isMoon(body) || !moonsOf(s, body).length };
}

/** The planet to keep in the picture beside a picked L1 or L2 of its list. */
export function pairOf(atlas: Atlas, at: At): Node | null {
  const n = atlas.nodes.get(at.sel);
  const planet = n && !at.group && nextTo(atlas.systems.get(n.system)!, n);
  return planet && at.list === planet.id ? planet : null;
}

/** Which list the panel shows: a body's id, or one of the lists above. */
export function listOf(atlas: Atlas, at: At, trip: boolean): string {
  if (at.group) return GROUP;
  const n = atlas.nodes.get(at.sel);
  if (n && isBody(n)) return n.id;
  if (at.list === SYSTEM || (at.list === TRIP && trip)) return at.list;
  if (!n) return trip ? TRIP : SYSTEM;
  const body = atlas.nodes.get(at.list);
  return body?.system === at.system ? body.id : (n.up ?? SYSTEM);
}

/** One level up: from a place's body to its planet, to the system. */
export function upFrom(atlas: Atlas, at: At): At {
  const top = home(at.system);
  if (at.group) return { ...top, sel: at.group.up ?? "", globe: !!at.group.up && onGround(at.group) };
  const f = focusOf(atlas, at);
  if (!f) return top;
  const s = atlas.systems.get(at.system)!;
  if (!isMoon(f.body) && at.globe && moonsOf(s, f.body).length) return { ...top, sel: f.body.id };
  return { ...top, sel: f.body.up ?? "" };
}

/** A place picked from list `from` opens inside it, picked again it closes;
 *  a body opens its own list. */
export function choose(atlas: Atlas, at: At, n: Node, from: string | null): At {
  if (isBody(n)) return { ...home(n.system), sel: n.id };
  const f = focusOf(atlas, at);
  const group = from === GROUP ? at.group : null;
  const list = from && !group ? from : "";
  if (from && n.system === at.system && n.id === at.sel) {
    const body = atlas.nodes.get(from);
    return { system: at.system, sel: body?.id ?? "", globe: !!(body && f?.globe), list, group };
  }
  const globe = n.kind === "outpost" || !!(f?.globe && n.system === at.system && f.body.id === n.up);
  return { system: n.system, sel: n.id, globe, list, group };
}

/** Picked on the map itself. */
export function pickOnMap(atlas: Atlas, at: At, n: Node, trip: boolean): At {
  if (n.group) return { ...home(at.system), group: { nodes: n.group, up: n.up, what: "" } };
  if (n.id === at.sel) return isBody(n) && !isMoon(n) ? { ...home(at.system), sel: n.id, globe: true } : at;
  const list = listOf(atlas, at, trip);
  const listed = at.group ? at.group.nodes.some((x) => x.id === n.id) : list === (n.up ?? SYSTEM) || list === n.around;
  return choose(atlas, at, n, !isBody(n) && listed ? list : null);
}

/** The view a place opens with. */
export function goal(atlas: Atlas, at: At, now: View | null, size: Size): View {
  const s = atlas.systems.get(at.system)!;
  const f = focusOf(atlas, at);
  if (at.group && !at.sel) {
    const { nodes, what } = at.group;
    if (what && !f) return wholeSystem(s, size);
    if (f?.globe) {
      const view = aroundBody(s, f.body, size, true);
      if (what) return { ...view, ...facing(sideWithMost(nodes.map((n) => n.off!))) };
      const face = facing(nodes.reduce<Vec>((t, n) => add(t, n.off!), [0, 0, 0]));
      return { ...view, s: view.s * 3.6, yaw: face.yaw - 14, pitch: face.pitch - 12 };
    }
    return aroundPlaces(now ?? wholeSystem(s, size), nodes, size);
  }
  const pair = pairOf(atlas, at);
  if (pair) {
    const from = now ?? wholeSystem(s, size);
    return aroundPlaces({ ...from, pitch: Math.max(from.pitch, 40) }, [pair, s.nodes.get(at.sel)!], size);
  }
  if (!f) return wholeSystem(s, size);
  const view = aroundBody(s, f.body, size, f.globe);
  const n = s.nodes.get(at.sel)!;
  return isBody(n) || !f.globe || !n.off ? view : { ...view, ...facing(n.off) };
}

const sameFocus = (atlas: Atlas, a: At, b: At): boolean => {
  const [p, q] = [focusOf(atlas, a), focusOf(atlas, b)];
  return a.system === b.system && a.group === b.group && !pairOf(atlas, a) && !pairOf(atlas, b) && p?.body.id === q?.body.id && p?.globe === q?.globe;
};

/** Where the camera goes when one moves on. With the same body in the middle
 *  it keeps how close it is, and moves only as far as the picked place needs. */
export function next(atlas: Atlas, from: At, to: At, now: View, size: Size): View {
  const view = goal(atlas, to, now, size);
  if (!sameFocus(atlas, from, to)) return view;
  const f = focusOf(atlas, to);
  const n = atlas.nodes.get(to.sel);
  const kept = { ...view, s: now.s, c: now.c };
  if (!f?.globe || !n || isBody(n)) {
    const still = { ...kept, yaw: now.yaw, pitch: now.pitch };
    if (!n || isBody(n)) return still;
    const v = turner(now)(sub(n.pos, now.c));
    const out = Math.abs(v[0] * now.s) > size.w * 0.45 || Math.abs(v[1] * now.s) > size.h * 0.42;
    return out ? { ...still, c: [n.pos[0], n.pos[1], now.c[2]] } : still;
  }
  // Close to the ground the spot belongs in the middle, not beside it.
  return now.s > view.s * 1.6 ? { ...kept, c: view.c, yaw: view.yaw - 14, pitch: view.pitch - 12 } : kept;
}

/** The spin that turns the side with the most of these towards us. */
export function sideWithMost(offs: Vec[]): Vec {
  const near = offs.map((a) => {
    const la = Math.hypot(...a);
    return offs.filter((b) => (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (la * Math.hypot(...b)) > 0.35);
  });
  const most = near.reduce((a, b) => (b.length > a.length ? b : a), []);
  return most.reduce<Vec>((t, v) => add(t, v), [0, 0, 0]);
}
export const turnedTo = (v: View, off: Vec): View => {
  const f = facing(off);
  return { ...v, yaw: v.yaw + turnBetween(v.yaw, f.yaw), pitch: f.pitch };
};

/** Zoomed out to this part of the view a place opens with, one leaves it;
 *  zoomed in to that part, one is there. Apart, so neither undoes the other. */
export const LEAVE = 0.45;
const ENTER = 0.6;
/** The planet one is zooming in on while the system is open, the one `on` is
 *  or belongs to, else the one in the middle, and from which zoom on it is the
 *  place to be. `globe`: it has no moons to stay among. */
export function ahead(atlas: Atlas, at: At, now: View, size: Size, on: Node | null = null): { planet: Node; from: number; globe: boolean } | null {
  if (at.group || focusOf(atlas, at)) return null;
  const s = atlas.systems.get(at.system)!;
  const away = (n: Node) => len(sub(n.pos, now.c));
  let own = on;
  while (own?.up) own = upOf(atlas, own);
  const picked = own && isBody(own) ? own : null;
  const planet = picked ?? s.planets.reduce<Node | null>((a, b) => (a && away(a) <= away(b) ? a : b), null);
  if (!planet || (!picked && away(planet) * now.s > Math.min(size.w, size.h) / 2)) return null;
  const globe = !moonsOf(s, planet).length;
  // A lone globe is far closer than a system's zoom goes: down from where
  // other planets open.
  return { planet, from: globe ? 1500 : aroundBody(s, planet, size, false).s * ENTER, globe };
}

/** Where zooming in on a planet among its moons leads: to the moon the cursor
 *  is `on`, out to an L1 or L2 at the edge, else down to the ground, on the
 *  side of a place it is on. */
export function below(atlas: Atlas, at: At, on: Node | null): At | null {
  const f = focusOf(atlas, at);
  if (!f || f.globe || at.group) return null;
  const top = home(at.system);
  if (on && isMoon(on)) return { ...top, sel: on.id };
  if (on && on.id !== f.body.id && on.up !== f.body.id) return pickOnMap(atlas, at, on, false);
  return { ...top, sel: on?.id ?? f.body.id, globe: true };
}

/** Whether it stands on the ground of its body, as far as one knows before
 *  that is read (`null` is what is known to have none): a laser platform is
 *  high above it, and not every body has one. */
export const standsOn = (n: Node, relief: (body: string) => unknown, land: (place: string) => unknown): boolean =>
  n.kind === "outpost" && n.outpost !== "laser" && !!n.up && relief(n.up) !== null && land(n.id) !== null;

/** What one gets to by going into a place: its outside in 3D, or straight
 *  its floor plan; `null`: the map ends there. */
export function intoOf(n: Node): "outside" | "floors" | null {
  if (n.group) return null;
  if (n.outside) return "outside";
  return n.maps.length ? "floors" : null;
}
/** From which zoom on one goes into the place one is zooming in on. `open`:
 *  the zoom the view opened with, `most`: as close as it goes. */
export const intoFrom = (open: number, most: number, system: boolean): number => (system ? Math.min(open * 8, most * 0.9) : open * 2.2);

/** The planet or moon before and after in its row. */
export function beside(s: System, body: Node): [Node, Node] | null {
  const planet = body.up && s.nodes.get(body.up);
  const row = planet ? moonsOf(s, planet).sort((a, b) => Math.hypot(...a.off!) - Math.hypot(...b.off!)) : s.planets;
  const i = row.indexOf(body);
  return row.length > 1 && i >= 0 ? [row[(i + row.length - 1) % row.length], row[(i + 1) % row.length]] : null;
}
