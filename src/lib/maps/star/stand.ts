// Down on a planet or moon, at a place or anywhere else. It is the globe's own picture that
// goes on: the same eye, but looking at the ground instead of the body's
// middle, so one can come as close as one likes. The way down also leans over
// from straight above to the side, and by the zoom alone: the way back up is
// the same one.

import { scale, type Orbit } from "$lib/maps/outside/model";
import type { Node } from "./atlas";
import { EYE, axesOf, type View } from "./camera";
import { groundAt, inPlace, into, onBody, outOf, type Frame, type Land } from "./land";
import { RAD, add, clamp, dot, lerp, len, ramp, sub, unit, type Vec } from "./vec";

export interface Stand {
  /** The place one is at; `null`: somewhere on the ground. */
  node: Node | null;
  body: Node;
  /** That spot, m from the body's middle. */
  at: Vec;
  /** What it looks at, m from the spot; both in the body's frame. */
  c: Vec;
  /** px per metre there. */
  s: number;
  /** Which way one looks close by, degrees: 0 is north, 90 east; and how far
   *  down, 90 is straight. */
  yaw: number;
  pitch: number;
  /** How the globe is turned, which is how it is seen from far. */
  from: { yaw: number; pitch: number };
}

type Axes = [Vec, Vec, Vec];
const cross = (a: Vec, b: Vec): Vec => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/** East, north and up at a place. */
export function compass(at: Vec): Axes {
  const up = unit(at);
  const east = Math.hypot(up[0], up[1]) < 1e-6 ? ([0, 1, 0] as Vec) : unit([-up[1], up[0], 0]);
  return [east, cross(up, east), up];
}
/** Right, up and away of the picture when one looks that way. */
function looking(at: Vec, yaw: number, pitch: number): Axes {
  const [east, north, up] = compass(at);
  const [cy, sy, cp, sp] = [Math.cos(yaw * RAD), Math.sin(yaw * RAD), Math.cos(pitch * RAD), Math.sin(pitch * RAD)];
  const ahead = add(add([0, 0, 0], north, cy), east, sy);
  const right = add(add([0, 0, 0], east, cy), north, -sy);
  const away = add(add([0, 0, 0], ahead, cp), up, -sp);
  return [right, cross(right, away), away];
}
/** The compass direction that is up in a picture. */
function heading(at: Vec, up: Vec): number {
  const [east, north] = compass(at);
  return Math.atan2(dot(up, east), dot(up, north)) / RAD;
}

/** From one way to look to the other, the shortest turn, `u` of it. */
function turned(a: Axes, b: Axes, u: number): Axes {
  if (u <= 0) return a;
  if (u >= 1) return b;
  // The turn from a to b as a matrix, its axis and how far it goes.
  const m = [0, 1, 2].map((i) => [0, 1, 2].map((j) => b[0][i] * a[0][j] + b[1][i] * a[1][j] + b[2][i] * a[2][j]));
  const angle = Math.acos(clamp((m[0][0] + m[1][1] + m[2][2] - 1) / 2, -1, 1));
  const about: Vec = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
  if (angle < 1e-7 || len(about) < 1e-9) return b;
  const k = unit(about);
  const [c, s] = [Math.cos(angle * u), Math.sin(angle * u)];
  return a.map((v) => add(add(add([0, 0, 0], v, c), cross(k, v), s), k, dot(k, v) * (1 - c))) as Axes;
}

/** One starts to lean over from this part of the body's radius, and is done
 *  this far from the ground (m). */
const HIGH = 1 / 8;
const LOW = 5000;
/** How far one has leaned over, 0 to 1. */
export function lean({ s, body }: Pick<Stand, "s" | "body">): number {
  const far = Math.log(EYE / s);
  const u = 1 - ramp(far, Math.log(LOW), Math.log(Math.max(body.radius * 1000 * HIGH, LOW * 4)));
  return u * u * (3 - 2 * u);
}

export const axesAt = (d: Stand): Axes => {
  const u = lean(d);
  return turned(axesOf(d.from), looking(d.at, d.yaw, d.pitch), u);
};
/** Where the eye is, m from the place. */
const eyeOf = (d: Stand, away: Vec): Vec => add(d.c, away, -EYE / d.s);

/** The globe's picture, taken over for a place on it: nothing moves. */
export function stood(v: View, node: Node | null, body: Node, at: Vec): Stand {
  const [, up, away] = axesOf(v);
  const eye = sub(add([0, 0, 0], sub(add(v.c, away, -EYE / v.s), body.pos), 1e9), at);
  const deep = Math.max(-dot(eye, away), 1);
  return { node, body, at, c: add(eye, away, deep), s: EYE / deep, yaw: heading(at, up), pitch: REST, from: { yaw: v.yaw, pitch: v.pitch } };
}
/** The spot of a globe under a point of the picture, m from its middle. */
export function ballUnder(v: View, body: Node, x: number, y: number): Vec | null {
  const [right, up, away] = axesOf(v);
  const eye = add([0, 0, 0], sub(add(v.c, away, -EYE / v.s), body.pos), 1e9);
  const way = unit(add(add(add([0, 0, 0], right, x), up, y), away, EYE));
  const b = dot(eye, way);
  const root = b * b - dot(eye, eye) + (body.radius * 1000) ** 2;
  return root > 0 ? add(eye, way, -b - Math.sqrt(root)) : null;
}
/** The same picture, held by another spot of the body. */
export function heldBy(d: Stand, node: Node | null, at: Vec): Stand {
  const c = sub(add(d.at, d.c), at);
  const ahead = looking(d.at, d.yaw, 0)[2];
  const [was, now] = [unit(d.at), unit(at)];
  const turn = (Math.atan2(now[1], now[0]) - Math.atan2(was[1], was[0])) / RAD;
  const rise = (Math.asin(clamp(now[2], -1, 1)) - Math.asin(clamp(was[2], -1, 1))) / RAD;
  // The globe is turned along, so from far this spot is seen like the last.
  const from = { yaw: d.from.yaw - turn, pitch: clamp(d.from.pitch + rise, -89, 90) };
  return { ...d, node, at, c, yaw: heading(at, ahead), from };
}
/** And handed back, as far as it looks like a globe does. */
export function risen(d: Stand): View {
  const away = axesOf(d.from)[2];
  const eye = eyeOf(d, away);
  const deep = Math.max(-dot(add(d.at, eye), away), 1);
  return { ...d.from, c: add(d.body.pos, add(add(d.at, eye), away, deep), 1e-9), s: (EYE / deep) * 1e9 };
}
/** How close one is when a globe opened at `open` (px per Gm) is seen by
 *  this much larger. */
export const closeness = (d: Stand, open: number, by: number): number => {
  const away = axesOf(d.from)[2];
  return EYE / Math.max(EYE / (open * by) / 1e-9 + dot(d.at, away), d.body.radius * 100);
};

/** As the star map's camera. */
export function viewOf(d: Stand): View {
  const [right, , away] = axesAt(d);
  const pitch = Math.asin(clamp(-away[2], -1, 1)) / RAD;
  const level = Math.hypot(away[0], away[1]) > 1e-9;
  const yaw = (level ? Math.atan2(away[0], away[1]) : Math.atan2(-right[1], right[0])) / RAD;
  const plain = axesOf({ yaw, pitch });
  const roll = Math.atan2(dot(right, plain[1]), dot(right, plain[0])) / RAD;
  return { c: add(d.body.pos, add(d.at, d.c), 1e-9), s: d.s * 1e9, yaw, pitch, roll };
}

/** Where a point (m from the place) is in the picture, from its middle, y up,
 *  px; `far` in m; `null` behind the eye. */
export function seenIn(d: Stand, p: Vec, axes = axesAt(d)): { x: number; y: number; far: number } | null {
  const v = sub(p, d.c);
  const far = EYE / d.s + dot(v, axes[2]);
  if (far * d.s < 1) return null;
  const k = EYE / far;
  return { x: dot(v, axes[0]) * k, y: dot(v, axes[1]) * k, far };
}
/** The ground (m from the place) under a point of the picture; `null` in the
 *  sky. Without its heights it is flat. */
export function groundUnder(d: Stand, land: Land | null, x: number, y: number): Vec | null {
  const axes = axesAt(d);
  const eye = eyeOf(d, axes[2]);
  const way = add(add(add([0, 0, 0], axes[0], x), axes[1], y), axes[2], EYE);
  const up = compass(d.at)[2];
  const down = -dot(way, up);
  if (down <= EYE * 0.01) return null;
  let p: Vec = [0, 0, 0];
  for (let i = 0, high = 0; i < 8; i++) {
    p = add(eye, way, (dot(eye, up) - high) / down);
    if (!land) break;
    const q = into(land, d.at, p);
    high = dot(outOf(land, d.at, groundAt(land, q[0], q[1])), up);
  }
  return p;
}

/** Closer or farther, with a point (m from the place) staying where it is in
 *  the picture; without one, what is in the middle. */
export function nearer(d: Stand, s: number, aim: Vec | null): Stand {
  const next = { ...d, s };
  const q = aim && seenIn(d, aim);
  if (!aim || !q) return next;
  // It also comes to the depth of what one looks at.
  const deep = ((q.far - EYE / d.s) * d.s) / s;
  const k = (EYE / s + deep) / EYE;
  const [right, up, away] = axesAt(next);
  return { ...next, c: add(add(add(aim, right, -q.x * k), up, -q.y * k), away, -deep) };
}
/** Turned by dragging (px). From far that turns the globe, but never so that
 *  the place is at its edge. */
export function turnedBy(d: Stand, dx: number, dy: number, least: number): Stand {
  const u = 1 - lean(d);
  const globe = { yaw: d.from.yaw + dx * 0.3 * u, pitch: clamp(d.from.pitch + dy * 0.25 * u, -89, 90) };
  const away = axesOf(globe)[2];
  const sees = u < 0.01 || -dot(away, unit(d.at)) > 0.5;
  return { ...d, yaw: d.yaw + dx * 0.3 * (1 - (sees ? u : 0)), pitch: clamp(d.pitch + dy * 0.25, least, 89), from: sees ? globe : d.from };
}
/** Moved over the ground by pixels, up hill and down. */
export function movedBy(d: Stand, dx: number, dy: number, land: Land | null): Stand {
  const [right, , away] = axesAt(d);
  const at = add(d.at, d.c);
  const up = unit(at);
  const ahead = unit(cross(up, right));
  // Seen from the side the ground is shorter; at the horizon without an end.
  const lies = Math.max(-dot(away, up), 0.3);
  const to = add(add(at, right, -dx / d.s), ahead, dy / d.s / lies);
  return { ...d, c: sub(footOf({ at: to, c: [0, 0, 0] }, land, len(at)), d.at) };
}
/** The ground straight above or below what one looks at, m from the body's
 *  middle; where it is not read, `high` from there. */
export function footOf({ at, c }: Pick<Stand, "at" | "c">, land: Land | null, high = len(at)): Vec {
  const p = add(at, c);
  if (land) {
    const q = into(land, p, [0, 0, 0]);
    if (Math.max(Math.abs(q[0]), Math.abs(q[1])) < land.reach * 0.9) high = len(outOf(land, [0, 0, 0], groundAt(land, q[0], q[1])));
  }
  return add([0, 0, 0], unit(p), high);
}

/** Which way one looks at a place that opens by itself, degrees down. */
const REST = 28;
/** Least tilt from which no hill is between the eye and what it looks at. */
export function leastPitch(d: Stand, land: Land | null): number {
  if (!land) return 10;
  const away = looking(d.at, d.yaw, 0)[2];
  const back = inPlace(land, away);
  const c = into(land, d.at, d.c);
  const far = Math.min(EYE / d.s, land.reach / 4);
  const long = Math.hypot(back[0], back[1]) || 1;
  let least = 4;
  for (let i = 1; i <= 24; i++) {
    const at = far * (i / 24) ** 2;
    const [x, y] = [c[0] - (back[0] / long) * at, c[1] - (back[1] / long) * at];
    const over = groundAt(land, x, y)[2] - Math.max(c[2], groundAt(land, c[0], c[1])[2]);
    least = Math.max(least, Math.atan2(over, at) / RAD + 3);
  }
  return Math.min(least, 60);
}

/** What the hologram's own camera sees, from where the globe's stands: `h` is
 *  the picture's height. The way one looks is kept for one of far off. */
export function standAs(d: Stand, place: Frame, o: Orbit, h: number, keep: boolean): Stand {
  const c = outOf(place, d.at, o.c);
  const [east, north] = compass(d.at);
  const eye = onBody(place, [Math.cos(o.yaw * RAD), Math.sin(o.yaw * RAD), 0]);
  const yaw = keep ? d.yaw : Math.atan2(-dot(eye, east), -dot(eye, north)) / RAD;
  return { ...d, c, s: scale(o, h), yaw, pitch: keep ? REST : o.pitch };
}
/** Between two of the same place, `u` from 0 to 1. */
export function onTheWay(a: Stand, b: Stand, u: number): Stand {
  if (u >= 1) return b;
  const e = u * u * (3 - 2 * u);
  const r = b.s / a.s;
  const s = a.s * r ** e;
  const k = Math.abs(r - 1) < 1e-3 ? 1 - e : (b.s / s - 1) / (r - 1);
  const turn = ((((b.yaw - a.yaw) % 360) + 540) % 360) - 180;
  return { ...b, s, c: add(b.c, sub(a.c, b.c), k), yaw: a.yaw + turn * e, pitch: lerp(a.pitch, b.pitch, e) };
}
