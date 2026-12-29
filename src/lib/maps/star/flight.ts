// Your ship on a planet or moon: where it is, the way it flew, the way to
// its target, and the ways flown before. Points are m from the body's middle
// in its own frame, as Rust has them. The lines are worked out here without a
// canvas, so they can be tested; `paintFlight` paints them.

import type { Inks } from "../paint";
import type { StayView } from "$lib/bindings";
import { isBody, type Atlas, type Node } from "./atlas";
import { EYE, NEAR, inSight, seenFrom, type View } from "./camera";
import type { Line, Spot } from "./scene";
import { compass } from "./stand";
import { RAD, add, clamp, dot, len, lerp, unit, type Vec } from "./vec";

export interface Flight {
  here: { at: Vec; heading: number | null; sure: number } | null;
  /** The way flown to there. */
  track: Vec[];
  target: Vec | null;
  /** The ways flown before. */
  past: Vec[][];
}
export interface FlightDrawn {
  past: Line[];
  track: Line[];
  way: Line[];
  /** How far off the ship may be, all around it. */
  ring: Line[];
  ship: { x: number; y: number; /** Where its nose points in the picture, radians. */ nose: number | null } | null;
  target: { x: number; y: number } | null;
}

/** A place one can fly to over the ground of its body. */
export const onGround = (n: Node): boolean => !!n.off && !n.group && (n.kind === "outpost" || n.kind === "city");

/** Along the ground from one point to the other, `u` of it. */
export function between(a: Vec, b: Vec, u: number): Vec {
  const [p, q] = [unit(a), unit(b)];
  const angle = Math.acos(clamp(dot(p, q), -1, 1));
  const r = lerp(len(a), len(b), u);
  if (angle < 1e-6) return add(add([0, 0, 0], a, 1 - u), b, u);
  const s = Math.sin(angle);
  const on = add(add([0, 0, 0], p, Math.sin((1 - u) * angle) / s), q, Math.sin(u * angle) / s);
  return add([0, 0, 0], unit(on), r);
}
/** So far (m) from a point in a compass direction, at the same height. */
export function stepped(at: Vec, heading: number, far: number): Vec {
  const [east, north, up] = compass(at);
  const ahead = add(add([0, 0, 0], north, Math.cos(heading * RAD)), east, Math.sin(heading * RAD));
  const angle = far / len(at);
  return add(add([0, 0, 0], up, Math.cos(angle) * len(at)), ahead, Math.sin(angle) * len(at));
}

export function flightIn(view: View, project: (p: Vec) => Spot, body: Node, f: Flight): FlightDrawn {
  const axes = seenFrom(view);
  const ball = axes(body.pos);
  /** Where a point is in the picture; `null` behind the globe or the eye. */
  const put = (p: Vec): Spot | null => {
    const world = add(body.pos, p, 1e-9);
    const v = axes(world);
    if (v[2] < -NEAR || !inSight(ball, [v[0] - ball[0], v[1] - ball[1], v[2] - ball[2]])) return null;
    return project(world);
  };
  const lines = (points: Vec[]): Line[] => {
    const out: Line[] = [];
    let was: Spot | null = null;
    for (const p of points) {
      const q = put(p);
      if (q && was) out.push([was.x, was.y, q.x, q.y]);
      was = q;
    }
    return out;
  };
  const { here } = f;
  const at = here && put(here.at);
  let ship: FlightDrawn["ship"] = null;
  if (here && at) {
    let nose: number | null = null;
    if (here.heading !== null) {
      // A few px ahead, whatever the zoom.
      const px = view.s * 1e-9 * (EYE / Math.max(EYE + at.z, EYE * 0.1));
      const ahead = put(stepped(here.at, here.heading, Math.min(12 / px, len(here.at) * 0.05)));
      if (ahead) nose = Math.atan2(ahead.y - at.y, ahead.x - at.x);
    }
    ship = { x: at.x, y: at.y, nose };
  }
  const around = here && here.sure > 0 ? Array.from({ length: 49 }, (_, i) => stepped(here.at, i * 7.5, here.sure)) : [];
  const goal = f.target && put(f.target);
  return {
    past: f.past.flatMap(lines),
    track: here ? lines([...f.track, here.at]) : [],
    way: here && f.target ? lines(Array.from({ length: 97 }, (_, i) => between(here.at, f.target!, i / 96))) : [],
    ring: lines(around),
    ship,
    target: goal ? { x: goal.x, y: goal.y } : null,
  };
}

export function paintFlight(ctx: CanvasRenderingContext2D, d: FlightDrawn | null, inks: Inks, dpr: number): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  if (!d) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  const stroke = (lines: Line[], ink: string, wide: number, dash: number[] = []) => {
    if (!lines.length) return;
    ctx.beginPath();
    let end: [number, number] | null = null;
    // In one go where one begins at the end of the last, or the dashes stutter.
    for (const [x0, y0, x1, y1] of lines) {
      if (!end || end[0] !== x0 || end[1] !== y0) ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      end = [x1, y1];
    }
    ctx.setLineDash(dash);
    ctx.strokeStyle = ink;
    ctx.lineWidth = wide;
    ctx.stroke();
    ctx.setLineDash([]);
  };
  const dark = inks.clear(70, "--bg-sunk");
  stroke(d.past, inks.clear(16, "--hue-rose"), 6);
  stroke(d.past, inks.clear(60, "--hue-rose"), 1.6);
  stroke(d.track, dark, 4);
  stroke(d.track, inks.clear(100, "--text-strong"), 2);
  stroke(d.way, dark, 4);
  stroke(d.way, inks.clear(100, "--primary"), 2, [7, 6]);
  stroke(d.ring, inks.clear(55, "--text-strong"), 1, [2, 4]);
  if (d.target) {
    const { x, y } = d.target;
    for (const [ink, wide] of [[dark, 5], [inks.clear(100, "--primary"), 2.2]] as const) { // prettier-ignore
      ctx.beginPath();
      ctx.arc(x, y, 9, 0, Math.PI * 2);
      ctx.strokeStyle = ink;
      ctx.lineWidth = wide;
      ctx.stroke();
    }
    ctx.fillStyle = inks.clear(100, "--primary");
    ctx.beginPath();
    ctx.arc(x, y, 3, 0, Math.PI * 2);
    ctx.fill();
  }
  if (d.ship) {
    ctx.save();
    ctx.translate(d.ship.x, d.ship.y);
    ctx.beginPath();
    if (d.ship.nose === null) ctx.arc(0, 0, 6, 0, Math.PI * 2);
    else {
      ctx.rotate(d.ship.nose);
      ctx.moveTo(12, 0);
      ctx.lineTo(-8, 7.5);
      ctx.lineTo(-4.5, 0);
      ctx.lineTo(-8, -7.5);
      ctx.closePath();
    }
    ctx.strokeStyle = inks.clear(90, "--bg-sunk");
    ctx.lineWidth = 4;
    ctx.stroke();
    ctx.fillStyle = inks.clear(100, "--text-strong");
    ctx.fill();
    ctx.restore();
  }
}

// ── Where you have been ─────────────────────────────────────────────────────

/** The places of each session, in order. Leaving an outpost one is on its
 *  moon and then in its system before one is anywhere: that says nothing
 *  where a place there is on the trail already. */
export function trailOf(atlas: Atlas, sessions: StayView[][]): { node: Node; at: number }[][] {
  return sessions
    .map((stays) => {
      const on = stays.flatMap((s) => {
        const node = atlas.nodes.get(s.place);
        return node ? [{ node, at: s.at }] : [];
      });
      const kept = on.filter(({ node }, i) => !isBody(node) || ![on[i - 1], on[i + 1]].some((x) => x && x.node.up === node.id));
      return kept.filter((x, i) => x.node !== kept[i - 1]?.node);
    })
    .filter((stays) => stays.length);
}

/** A way between two places, there and back alike. */
export interface Way {
  a: Node;
  b: Node;
  /** How often it was flown, */
  times: number;
  /** and how long ago the last time: 0 is the newest of all, 1 the oldest. */
  ago: number;
}
/** What the trail has in one system, each way once. */
export function waysOf(trail: { node: Node; at: number }[][], legs: (a: Node, b: Node) => [Node, Node][]): Way[] {
  const ways = new Map<string, { a: Node; b: Node; times: number; last: number }>();
  for (const stays of trail) {
    for (const [i, to] of stays.entries()) {
      for (const [a, b] of i ? legs(stays[i - 1].node, to.node) : []) {
        const key = [a.id, b.id].sort().join("|");
        const was = ways.get(key);
        ways.set(key, { a, b, times: (was?.times ?? 0) + 1, last: Math.max(was?.last ?? 0, to.at) });
      }
    }
  }
  const all = [...ways.values()];
  const [first, last] = [Math.min(...all.map((w) => w.last)), Math.max(...all.map((w) => w.last))];
  return all.map(({ last: at, ...w }) => ({ ...w, ago: last > first ? (last - at) / (last - first) : 0 }));
}

// ── In words ────────────────────────────────────────────────────────────────

/** Meters, or kilometers from one on. */
export const far = (m: number): string => (m < 995 ? `${Math.round(m / 10) * 10} m` : `${(m / 1000).toFixed(m < 99_500 ? 1 : 0)} km`);
/** The target is nearer than the position is sure: which way it lies, and how
 *  far, nobody can say. */
export const closeBy = (way: { distance: number } | null, sure: number | null): boolean => !!way && sure !== null && way.distance < sure;
/** Minutes and seconds. */
export function clock(s: number): string {
  const all = Math.round(s);
  const [h, m, rest] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, String(all % 60).padStart(2, "0")];
  return h ? `${h}:${String(m).padStart(2, "0")}:${rest}` : `${m}:${rest}`;
}
/** The least and the most it can be; one time when they are the same. */
export function clocks([least, most]: [number, number]): string {
  const [a, b] = [clock(least), clock(most)];
  return a === b ? a : `${a} to ${b}`;
}
/** Which way to turn; close enough to ahead it is just that. */
export const turn = (deg: number): string => (Math.abs(deg) < 1.5 ? "Straight on" : `${Math.round(Math.abs(deg))}° ${deg > 0 ? "right" : "left"}`);
