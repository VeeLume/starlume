// The one camera over the game's own positions. `c` is the point in the
// middle of the free part of the picture, `s` pixels per Gm.

import { isMoon, type Node, type System } from "./atlas";
import { RAD, add, clamp, dot, len, lerp, middleOf, ramp, sub, turnBetween, type Vec } from "./vec";

export interface View {
  c: Vec;
  s: number;
  /** Degrees; pitch 90 looks straight down. */
  yaw: number;
  pitch: number;
  /** Turned in the picture's own plane; only down at a place (stand.ts). */
  roll?: number;
}
/** The part of the picture that nothing covers, px. */
export interface Size {
  w: number;
  h: number;
}

/** How far the eye stands back, px: a light perspective. */
export const EYE = 2600;
/** What comes closer to the eye than this is not magnified further, px. */
export const NEAR = EYE * 0.6;
/** Every map opens turned the same way, so a place is where you last saw it. */
const OPEN = { yaw: -30, pitch: 52 };

type Turn = Pick<View, "yaw" | "pitch" | "roll">;
/** Into the camera's axes: right, up, away. */
export function turner(v: Turn): (p: Vec) => Vec {
  const [a, b] = [Math.cos(v.yaw * RAD), Math.sin(v.yaw * RAD)];
  const [sp, cp] = [Math.sin(v.pitch * RAD), Math.cos(v.pitch * RAD)];
  const [cr, sr] = [Math.cos((v.roll ?? 0) * RAD), Math.sin((v.roll ?? 0) * RAD)];
  return (p) => {
    const x = p[0] * a - p[1] * b;
    const y = p[0] * b + p[1] * a;
    const up = y * sp + p[2] * cp;
    return [x * cr + up * sr, up * cr - x * sr, y * cp - p[2] * sp];
  };
}
/** Those axes themselves. */
export function axesOf(v: Turn): [Vec, Vec, Vec] {
  const turn = turner(v);
  const [x, y, z] = [turn([1, 0, 0]), turn([0, 1, 0]), turn([0, 0, 1])];
  return [0, 1, 2].map((i): Vec => [x[i], y[i], z[i]]) as [Vec, Vec, Vec];
}

/** A body's symbol, px: small ones stay visible, big ones stay apart. */
function symbol(b: Node, s: number): number {
  const g = ramp(Math.log10(s), 1.3, 3.2);
  return isMoon(b)
    ? lerp(2.4, 7, g) * (b.radius / 300) ** 0.35
    : clamp(7.5 + 5.5 * Math.log10(b.radius / 300), 7, 15) * lerp(1, 1.9, g);
}
/** Its true size, px. */
export const trueSize = (b: Node, s: number): number => (b.radius / 1e6) * s;
export const drawnSize = (b: Node, s: number): number => Math.max(symbol(b, s), trueSize(b, s));

/** The camera's axes, px: right, up, away, from what it looks at. */
export function seenFrom(v: View): (p: Vec) => Vec {
  const turn = turner(v);
  return (p) => {
    const q = turn(sub(p, v.c));
    return [q[0] * v.s, q[1] * v.s, q[2] * v.s];
  };
}
/** The edge of a ball in the picture, from its middle (y up, px). Close by
 *  one sees less than half of it, and that larger. */
export function rimOf(ball: Vec, r: number): { x: number; y: number; r: number } {
  const deep = Math.max(EYE + ball[2], EYE * 0.1);
  const w = Math.max(deep * deep - r * r, deep * deep * 0.3);
  const k = (EYE * deep) / w;
  return { x: ball[0] * k, y: ball[1] * k, r: (EYE * r) / Math.sqrt(w) };
}
/** Whether a spot on a ball is on the side one sees; both in the camera's
 *  axes, the spot from the ball's middle. What is as close as NEAR is seen
 *  straight on, and on a large screen a ball can reach past the eye. */
export const inSight = (ball: Vec, spot: Vec): boolean =>
  ball[2] + spot[2] < -NEAR ? spot[2] < 0 : -dot(spot, add(ball, spot)) - spot[2] * EYE > 0;

/** The spot of the system's plane under a point of the picture, counted from
 *  the middle (x right, y up, px). Dragging and zooming hold on to it. */
export function under(v: View, x: number, y: number): [number, number] {
  const [a, b] = [Math.cos(v.yaw * RAD), Math.sin(v.yaw * RAD)];
  const [sp, cp] = [Math.sin(v.pitch * RAD), Math.cos(v.pitch * RAD)];
  const g = (y * EYE) / (v.s * Math.max(sp * EYE - y * cp, EYE * 0.04));
  const h = (x * (EYE + g * cp * v.s)) / (v.s * EYE);
  return [v.c[0] + h * a + g * b, v.c[1] + g * a - h * b];
}

/** Moved so that a spot of the plane lies under a point of the picture, but
 *  never farther than `far` from `mid`. */
export function hold(v: View, spot: [number, number], at: [number, number], mid: Vec, far: number): View {
  const u = under(v, at[0], at[1]);
  let d = sub([v.c[0] + spot[0] - u[0], v.c[1] + spot[1] - u[1], v.c[2]], mid);
  const l = Math.hypot(d[0], d[1]);
  if (l > far) d = [(d[0] * far) / l, (d[1] * far) / l, d[2]];
  return { ...v, c: [mid[0] + d[0], mid[1] + d[1], v.c[2]] };
}

/** Zoomed by `k` around a place seen at `at` (from the middle, y up, px): it
 *  stays right there, also one that is not on the system's plane. */
export function around(v: View, k: number, pos: Vec, at: [number, number]): View {
  const s = v.s * k;
  const [px, py] = at;
  // Its height over the view has to go faster than the zoom makes it grow.
  const dz = (pos[2] - v.c[2]) * Math.min(1, k ** -1.5);
  const [a, b] = [Math.cos(v.yaw * RAD), Math.sin(v.yaw * RAD)];
  const [sp, cp] = [Math.sin(v.pitch * RAD), Math.cos(v.pitch * RAD)];
  const g = (py * EYE - dz * s * (py * sp + cp * EYE)) / (s * Math.max(sp * EYE - py * cp, EYE * 0.04));
  const h = (px * (EYE + (g * cp - dz * sp) * s)) / (s * EYE);
  return { ...v, s, c: [pos[0] - h * a - g * b, pos[1] - g * a + h * b, pos[2] - dz] };
}

/** Zoomed out past all of a system (`open`), its star comes back to the
 *  middle, however far to the side one was. */
export function settled(v: View, was: number, open: number): View {
  if (v.s >= open) return v;
  const low = open * LEAST;
  const k = clamp((v.s - low) / Math.max(Math.min(was, open) - low, 1e-9), 0, 1);
  return { ...v, c: [v.c[0] * k, v.c[1] * k, v.c[2] * k] };
}
/** A system zooms out to this part of the view that shows all of it. */
export const LEAST = 0.7;

/** A globe turned by dragging (px) about its own middle, wherever that is in
 *  the picture: close to it slower, or the ground would run away. */
export function rolled(v: View, dx: number, dy: number, body: { pos: Vec; radius: number }): View {
  const r = body.radius / 1e6;
  const [right, up, away] = axesOf(v);
  const off = sub(v.c, body.pos);
  const own = [dot(off, right), dot(off, up), dot(off, away)];
  // The ground in the middle goes a bit faster than the cursor.
  const high = Math.max(EYE / v.s - own[2] - r, 0);
  const k = Math.min(0.3, (1.3 * high) / EYE / r / RAD);
  const to = { ...v, yaw: v.yaw + dx * k, pitch: clamp(v.pitch + dy * k * 0.85, -85, 90) };
  const [r2, u2, a2] = axesOf(to);
  return { ...to, c: add(add(add(body.pos, r2, own[0]), u2, own[1]), a2, own[2]) };
}
/** Moved by pixels in the picture's own plane, for a globe: it has no plane
 *  to hold on to. Never so far from `mid` that it is gone. */
export function shift(v: View, dx: number, dy: number, mid: Vec, far: number): View {
  const [a, b] = [Math.cos(v.yaw * RAD), Math.sin(v.yaw * RAD)];
  const [sp, cp] = [Math.sin(v.pitch * RAD), Math.cos(v.pitch * RAD)];
  const c = add(add(v.c, [a, -b, 0], -dx / v.s), [b * sp, a * sp, cp], dy / v.s);
  const d = sub(c, mid);
  const l = len(d);
  return { ...v, c: l > far ? add(mid, d, far / l) : c };
}

/** Zoomed by `k` onto a place of a globe: it stays where it is seen. */
export function onto(v: View, k: number, pos: Vec, mid: Vec, far: number): View {
  const [x, y, z] = turner(v)(sub(pos, v.c));
  // Coming closer, the light perspective moves it too.
  const by = (EYE + z * v.s * k) / (EYE + z * v.s) - k;
  return shift({ ...v, s: v.s * k }, x * v.s * by, -y * v.s * by, mid, far);
}

/** Zoomed out from `was`, the body is back in the middle by `low`. */
export function homed(v: View, was: number, low: number, mid: Vec): View {
  const k = clamp((v.s - low) / Math.max(was - low, 1e-9), 0, 1);
  return { ...v, c: add(mid, sub(v.c, mid), k) };
}

/** The whole system, its star in the middle. */
export function wholeSystem(s: System, { w, h }: Size): View {
  const reach: Vec[] = s.free.filter((p) => p.kind !== "rock").map((p) => p.pos);
  for (const p of s.planets) {
    const r = len(p.pos);
    for (let i = 0; i < 24; i++) reach.push([r * Math.cos((i * Math.PI) / 12), r * Math.sin((i * Math.PI) / 12), 0]);
  }
  const turn = turner(OPEN);
  let [mx, my] = [1, 1];
  for (const p of reach) {
    const v = turn(p);
    mx = Math.max(mx, Math.abs(v[0]));
    my = Math.max(my, Math.abs(v[1]));
  }
  return { ...OPEN, c: [0, 0, 0], s: Math.min((w / 2 - Math.min(80, w * 0.1)) / mx, (h / 2 - Math.min(44, h * 0.07)) / my) };
}

/** A planet with what circles it, or a globe that fills the picture. */
export function aroundBody(s: System, b: Node, { w, h }: Size, globe: boolean): View {
  const half = Math.min(w, h) / 2;
  const circling = (s.kids.get(b.id) ?? []).filter((k) => isMoon(k) || k.kind === "rock");
  if (!globe && circling.length) {
    return { c: b.pos, s: (half * 0.86) / Math.max(...circling.map((k) => len(k.off!))), yaw: 14, pitch: 50 };
  }
  return { c: b.pos, s: (half * 0.66) / (b.radius / 1e6), yaw: 14, pitch: 18 };
}

/** Turned so that a spot on a globe faces us, a little off the middle. */
export const facing = (off: Vec): Pick<View, "yaw" | "pitch"> => ({
  yaw: -90 - Math.atan2(off[1], off[0]) / RAD + 14,
  pitch: clamp(Math.asin(off[2] / (len(off) || 1)) / RAD + 12, -80, 88),
});

/** Close enough to tell a handful of places apart. */
export function aroundPlaces(v: View, places: Node[], { w, h }: Size): View {
  const c = middleOf(places.map((n) => n.pos));
  const reach = Math.max(...places.map((n) => len(sub(n.pos, c))), 1e-9);
  return { ...v, c, s: Math.min((Math.min(w, h) * 0.36) / reach, 4000) };
}

/** All of these points in the picture, seen from where one already looks:
 *  no closer than `most`, px per Gm. */
export function framing(v: View, points: Vec[], { w, h }: Size, most: number): View {
  const axes = axesOf(v);
  const [x, y, z] = axes.map((axis) => {
    const on = points.map((p) => dot(p, axis));
    const [lo, hi] = [Math.min(...on), Math.max(...on)];
    return { mid: (lo + hi) / 2, wide: hi - lo };
  });
  const c = add(add(add([0, 0, 0], axes[0], x.mid), axes[1], y.mid), axes[2], z.mid);
  return { ...v, c, s: Math.min(Math.max(w - 200, w / 2) / Math.max(x.wide, 1e-9), Math.max(h - 170, h / 2) / Math.max(y.wide, 1e-9), most) };
}
/** A part `k` of the way from one view to another, at once. */
export const towards = (a: View, b: View, k: number): View => ({
  s: a.s * (b.s / a.s) ** k,
  c: add(a.c, sub(b.c, a.c), k),
  yaw: a.yaw + turnBetween(a.yaw, b.yaw) * k,
  pitch: lerp(a.pitch, b.pitch, k),
});

const ease = (u: number) => (u < 0.5 ? 4 * u ** 3 : 1 - (-2 * u + 2) ** 3 / 2);
/** Between two views at `u` of the way: zooming and moving at once stays on
 *  the straight line between them, turning goes the short way around. */
export function between(a: View, b: View, u: number): View {
  if (u >= 1) return b;
  const e = ease(u);
  const r = b.s / a.s;
  const s = a.s * r ** e;
  const k = Math.abs(r - 1) < 1e-3 ? 1 - e : (b.s / s - 1) / (r - 1);
  return {
    s,
    c: add(b.c, sub(a.c, b.c), k),
    yaw: a.yaw + turnBetween(a.yaw, b.yaw) * e,
    pitch: lerp(a.pitch, b.pitch, e),
  };
}

/** A length that reads well on the scale bar at this zoom, Gm. */
export function scaleOf(s: number): number {
  const most = 150 / s;
  const step = 10 ** Math.floor(Math.log10(most));
  return step * (most / step >= 5 ? 5 : most / step >= 2 ? 2 : 1);
}
