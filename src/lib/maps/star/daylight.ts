// Where a planet or moon has day, right now. The game turns every body by its
// own clock, which runs from the real date: nobody has to look at the sky.
//
// The turn is a tiny speed times a very long time, so how the game rounds that
// speed decides where the body stands: one step of a 32-bit float is up to 18
// degrees. Each `f` below is a rounding of the game's (5.0). Checked with 104
// positions the game showed on Monox, Bloom and Pyro VI: 0.1 degrees off at
// most by the server's clock; a PC's is seconds beside it.

import type { Node } from "./atlas";
import { clamp, dot, unit, type Vec } from "./vec";

const f = Math.fround;
/** Radians a second of what turns once in 24 hours. */
const DAILY = (() => {
  const turn = f(2 * Math.PI);
  const perSecond = f(f(f(turn / 24) / 60) / 60);
  return f(f(f(perSecond / f(turn / 360)) * f(Math.PI)) / 180);
})();
/** The game's clock stood at 2950 when ours said 2020, and counts from 1970. */
const AHEAD = (Date.UTC(2950, 0, 1) - Date.UTC(1970, 0, 1)) / 6 - Date.UTC(2020, 0, 1);
/** Ticks of 100 ns in a millisecond. */
const TICKS = 10_000n;

/** Radians a second. */
const speedOf = (hours: number): number => f(f(24 / f(hours)) * DAILY);

/** How far a body has turned at this moment, radians. `hours`: its day. */
export function turnOf(hours: number, now: number): number {
  const w = speedOf(hours);
  const round = BigInt(Math.trunc(((2 * Math.PI) / w) * 1e7));
  const at = (BigInt(Math.round(AHEAD + now)) * TICKS) % round;
  return f(Number(at) * 1e-7) * w;
}

/** The way to the star in the body's own frame. A body that does not turn
 *  keeps its face to it. */
export function sunOf(b: Pick<Node, "pos" | "day">, now: number): Vec {
  const a = b.day ? -turnOf(b.day, now) : 0;
  const [c, s] = [Math.cos(a), Math.sin(a)];
  const [x, y, z] = unit([-b.pos[0], -b.pos[1], -b.pos[2]]);
  return [x * c - y * s, x * s + y * c, z];
}

export interface Light {
  day: boolean;
  /** Until the sun sets, or rises, s; `null` where it never does. */
  turns: number | null;
}
/** What light a spot of a body has: `off` from its middle, any length. */
export function lightAt(b: Pick<Node, "pos" | "day">, off: Vec, now: number): Light {
  const sun = sunOf(b, now);
  const up = unit(off);
  const day = dot(up, sun) > 0;
  if (!b.day) return { day, turns: null };
  // Its axis is z: only x and y change. Up goes from west to east.
  const [flat, level] = [Math.hypot(up[0], up[1]) * Math.hypot(sun[0], sun[1]), up[2] * sun[2]];
  if (flat <= Math.abs(level)) return { day, turns: null };
  const half = Math.acos(clamp(-level / flat, -1, 1));
  const past = Math.atan2(up[1], up[0]) - Math.atan2(sun[1], sun[0]);
  const hour = Math.atan2(Math.sin(past), Math.cos(past));
  const left = day ? half - hour : hour < -half ? -half - hour : 2 * Math.PI - half - hour;
  return { day, turns: left / speedOf(b.day) };
}

/** "2 h 52 min", "9 min". */
export function lasting(s: number): string {
  const min = Math.max(1, Math.round(s / 60));
  const h = Math.floor(min / 60);
  return h ? `${h} h${min % 60 ? ` ${min % 60} min` : ""}` : `${min} min`;
}
