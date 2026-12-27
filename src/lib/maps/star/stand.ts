// Down on a planet or moon, at a place or anywhere else. It is the globe's own picture that
// goes on: the same eye, but looking at the ground instead of the body's
// middle, so one can come as close as one likes. Zooming never turns it: that
// is for dragging. Only far up the globe's own way to be seen comes back.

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
  /** How far the horizon slants, degrees: a globe is seen from any side, and
   *  the ground under it then as well, until one turns. */
  slip: number;
  /** From this far (m) on one looks that way; farther off the globe's own way
   *  comes back. */
  low: number;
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
function looking(at: Vec, yaw: number, pitch: number, slip = 0): Axes {
  const [east, north, up] = compass(at);
  const [cy, sy, cp, sp] = [Math.cos(yaw * RAD), Math.sin(yaw * RAD), Math.cos(pitch * RAD), Math.sin(pitch * RAD)];
  const ahead = add(add([0, 0, 0], north, cy), east, sy);
  const right = add(add([0, 0, 0], east, cy), north, -sy);
  const side = slip ? add(add([0, 0, 0], right, Math.cos(slip * RAD)), up, Math.sin(slip * RAD)) : right;
  const away = add(add([0, 0, 0], ahead, cp), cross(side, ahead), -sp);
  return [side, cross(side, away), away];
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

/** From this part of a body's radius on it is the ground one looks at, and no
 *  globe any more. */
const LOW = 0.3;
const lowOf = (body: Node) => body.radius * 1000 * LOW;
/** Whose way to look counts: 0 the globe's, 1 one's own. */
export function lean({ s, low }: Pick<Stand, "s" | "low">): number {
  const u = 1 - ramp(Math.log(EYE / s), Math.log(low), Math.log(low * 4));
  return u * u * (3 - 2 * u);
}
/** How one looks, as seen from a spot of the ground. */
function pose(at: Vec, [right, , away]: Axes): Pick<Stand, "yaw" | "pitch" | "slip"> {
  const up = unit(at);
  const ahead = unit(cross(up, right));
  const pitch = Math.atan2(-dot(away, cross(right, ahead)), dot(away, ahead)) / RAD;
  return { yaw: heading(at, ahead), pitch, slip: Math.asin(clamp(dot(right, up), -1, 1)) / RAD };
}

export const axesAt = (d: Stand): Axes => {
  const u = lean(d);
  return turned(axesOf(d.from), looking(d.at, d.yaw, d.pitch, d.slip), u);
};
/** Where the eye is, m from the place. */
const eyeOf = (d: Stand, away: Vec): Vec => add(d.c, away, -EYE / d.s);

/** The globe's picture, taken over for a place on it: nothing moves. */
export function stood(v: View, node: Node | null, body: Node, at: Vec): Stand {
  const axes = axesOf(v);
  const away = axes[2];
  const eye = sub(add([0, 0, 0], sub(add(v.c, away, -EYE / v.s), body.pos), 1e9), at);
  const deep = Math.max(-dot(eye, away), 1);
  return { node, body, at, c: add(eye, away, deep), s: EYE / deep, ...pose(at, axes), low: lowOf(body), from: { yaw: v.yaw, pitch: v.pitch } };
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
/** The same picture, held by another spot of the body. `along`: one has moved
 *  there and looks at it as at the last, with the ground under one bent. */
export function heldBy(d: Stand, node: Node | null, at: Vec, along = false): Stand {
  const c = sub(add(d.at, d.c), at);
  const look = along ? { yaw: heading(at, looking(d.at, d.yaw, 0)[2]) } : pose(at, looking(d.at, d.yaw, d.pitch, d.slip));
  const [was, now] = [unit(d.at), unit(at)];
  const turn = (Math.atan2(now[1], now[0]) - Math.atan2(was[1], was[0])) / RAD;
  const rise = (Math.asin(clamp(now[2], -1, 1)) - Math.asin(clamp(was[2], -1, 1))) / RAD;
  // The globe is turned along, so from far this spot is seen like the last.
  const from = { yaw: d.from.yaw - turn, pitch: clamp(d.from.pitch + rise, -89, 90) };
  return { ...d, ...look, node, at, c, from };
}
/** The same picture, taken in hand: from here on `yaw` and `pitch` are how one
 *  looks, about the ground in the middle of the picture. Halfway to a globe
 *  they are only a part of it, and turning them moves it any which way. */
export function inHand(d: Stand, land: Land | null): Stand {
  const settled = lean(d) === 1;
  if (settled && !land) return d;
  const axes = axesAt(d);
  const away = axes[2];
  const spot = add(d.at, d.c);
  const eye = add(spot, away, -EYE / d.s);
  // What one looks at may be off the ground, as the globe's middle was.
  let deep = 0;
  const ground = land && groundUnder(d, land, 0, 0);
  if (ground && Math.abs(len(footOf({ at: d.at, c: ground }, land)) - len(add(d.at, ground))) < (0.01 * EYE) / d.s) deep = dot(sub(add(d.at, ground), eye), away);
  else if (-dot(away, unit(spot)) > 0.35) {
    const b = dot(eye, away);
    const root = b * b - dot(eye, eye) + len(footOf(d, land)) ** 2;
    if (root > 0) deep = -b - Math.sqrt(root);
  }
  // Over the next hill lies another country.
  const near = (deep * d.s) / EYE;
  let to = d;
  if (near > 0.2 && near < 5) {
    const p = add(eye, away, deep);
    to = { ...(d.node ? d : heldBy(d, null, p)), s: EYE / deep };
    to = { ...to, c: sub(p, to.at) };
  }
  if (settled) return to;
  return { ...to, ...pose(to.at, axes), low: Math.max(lowOf(d.body), EYE / to.s) };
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
/** Turned by dragging (px) what one has in hand, about what one looks at. A
 *  slant is gone after a while. */
export function turnedBy(d: Stand, dx: number, dy: number, least: number): Stand {
  return { ...d, yaw: d.yaw + dx * 0.3, pitch: clamp(d.pitch + dy * 0.25, least, Math.max(89, d.pitch)), slip: d.slip * Math.max(0, 1 - Math.hypot(dx, dy) / 300) };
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
export const REST = 28;
/** With the eye above the ground, whatever was moved or read anew. */
export function above(d: Stand, land: Land | null): Stand {
  if (!land || lean(d) < 1) return d;
  const eye = add(d.at, eyeOf(d, axesAt(d)[2]));
  const least = len(footOf({ at: eye, c: [0, 0, 0] }, land, 0)) + (EYE / d.s) * 0.02;
  const under = least - len(eye);
  return under > 0 ? { ...d, c: add(d.c, unit(eye), under) } : d;
}
/** So many steps of 5 degrees one looks for hills to each side. */
const WIDE = 7;
/** Least tilt from which no hill is between the eye and what it looks at.
 *  Hills to the sides count too, the less the farther beside: turning, one
 *  rises over them slowly and not at once. */
export function leastPitch(d: Stand, land: Land | null): number {
  if (!land) return 10;
  const away = looking(d.at, d.yaw, 0)[2];
  const back = inPlace(land, away);
  const c = into(land, d.at, d.c);
  const far = Math.min(EYE / d.s, land.reach / 4);
  const long = Math.hypot(back[0], back[1]) || 1;
  const [bx, by] = [-back[0] / long, -back[1] / long];
  const from = Math.max(c[2], groundAt(land, c[0], c[1])[2]);
  let least = 4;
  for (let j = -WIDE; j <= WIDE; j++) {
    const [cs, sn] = [Math.cos(j * 5 * RAD), Math.sin(j * 5 * RAD)];
    const [x, y] = [bx * cs - by * sn, bx * sn + by * cs];
    // A bump right at what one looks at hides nothing of the rest.
    for (let i = 8; i <= 24; i++) {
      const at = far * (i / 24) ** 2;
      const over = groundAt(land, c[0] + x * at, c[1] + y * at)[2] - from;
      least = Math.max(least, (Math.atan2(over, at) / RAD + 3) * (1 - Math.abs(j) / (WIDE + 1)));
    }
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
  return { ...d, c, s: scale(o, h), yaw, pitch: keep ? REST : o.pitch, slip: 0 };
}
/** Between two of the same place, `u` from 0 to 1. */
export function onTheWay(a: Stand, b: Stand, u: number): Stand {
  if (u >= 1) return b;
  const e = u * u * (3 - 2 * u);
  const r = b.s / a.s;
  const s = a.s * r ** e;
  const k = Math.abs(r - 1) < 1e-3 ? 1 - e : (b.s / s - 1) / (r - 1);
  const turn = ((((b.yaw - a.yaw) % 360) + 540) % 360) - 180;
  return { ...b, s, c: add(b.c, sub(a.c, b.c), k), yaw: a.yaw + turn * e, pitch: lerp(a.pitch, b.pitch, e), slip: lerp(a.slip, b.slip, e) };
}
