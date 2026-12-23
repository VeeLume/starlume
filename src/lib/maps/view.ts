// Where the eye is over a floor plan, and where marks and names fit on it.
// Metres on the plan (y up), pixels on screen (y down).

import type { Floor } from "$lib/bindings";

/** The point in the middle of the free part of the stage, and pixels per
 *  metre. */
export interface View {
  x: number;
  y: number;
  s: number;
}
/** Left, top, right, bottom (on screen) or west, south, east, north. */
export type Box = [number, number, number, number];

/** The stage: its size, and what the panels leave free of it. */
export interface Stage {
  w: number;
  h: number;
  free: Box;
}

const MOST = 40;

export const middle = (st: Stage): [number, number] => [(st.free[0] + st.free[2]) / 2, (st.free[1] + st.free[3]) / 2];

/** The rectangle around a floor's ground, metres. */
export function bounds(floor: Floor): Box {
  const b: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const shape of floor.ground) {
    for (const [x, y] of shape[0] ?? []) {
      b[0] = Math.min(b[0], x / 100);
      b[1] = Math.min(b[1], y / 100);
      b[2] = Math.max(b[2], x / 100);
      b[3] = Math.max(b[3], y / 100);
    }
  }
  return b[0] <= b[2] ? b : [-10, -10, 10, 10];
}

/** The whole box in the free part of the stage. */
export function fit(b: Box, st: Stage, pad = 36): View {
  const w = Math.max(40, st.free[2] - st.free[0] - pad * 2);
  const h = Math.max(40, st.free[3] - st.free[1] - pad * 2);
  return {
    x: (b[0] + b[2]) / 2,
    y: (b[1] + b[3]) / 2,
    s: Math.min(MOST, w / Math.max(8, b[2] - b[0]), h / Math.max(8, b[3] - b[1])),
  };
}

/** Closer by `k`, with the plan's point under `at` (from the middle of the
 *  view, y down) staying where it is. */
export function zoom(v: View, k: number, whole: View, at: [number, number] = [0, 0]): View {
  const s = Math.min(MOST, Math.max(whole.s * 0.6, v.s * k));
  return { x: v.x + at[0] / v.s - at[0] / s, y: v.y - at[1] / v.s + at[1] / s, s };
}

/** Moved by pixels, never so far that the floor is gone. */
export function pan(v: View, dx: number, dy: number, b: Box): View {
  const within = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));
  return { s: v.s, x: within(v.x - dx / v.s, b[0], b[2]), y: within(v.y + dy / v.s, b[1], b[3]) };
}

/** A length for the scale bar that reads well at this zoom, metres. */
export const scaleBar = (s: number): number => [500, 200, 100, 50, 20, 10, 5, 2].find((m) => m * s <= 120) ?? 1;

export type Side = "r" | "l" | "b" | "t";

export interface Mark {
  id: string;
  /** Metres. */
  at: [number, number];
  name: string;
  /** The lower, the earlier it gets its place. */
  rank: number;
  kind: "spot" | "small" | "room";
}

export interface Placed {
  id: string;
  x: number;
  y: number;
  /** Where the name goes; none fits: it shows on hover only. */
  side: Side | null;
}

const HALF = { spot: 12, small: 9, room: 0 };
/** Marks closer than this move apart, and by no more than that. */
const APART = 26;
const STRAY = 30;

const hits = (taken: Box[], b: Box) => taken.some((t) => b[0] < t[2] && b[2] > t[0] && b[1] < t[3] && b[3] > t[1]);

/** Marks and names on screen: marks on one spot move apart a little, each
 *  name goes to the first side that is free, the important ones first. A
 *  small mark or a room's name without a free spot is left out. */
export function place(marks: Mark[], v: View, st: Stage, blocked: Box[], first?: string): Placed[] {
  const [cx, cy] = middle(st);
  const rank = (m: Mark) => (m.id === first ? -1 : m.rank);
  const on = marks
    .map((m) => ({ m, x: cx + (m.at[0] - v.x) * v.s, y: cy - (m.at[1] - v.y) * v.s }))
    .filter(({ x, y }) => x > -20 && y > -20 && x < st.w + 20 && y < st.h + 20)
    .sort((a, b) => rank(a.m) - rank(b.m) || b.m.at[1] - a.m.at[1]);

  const big = on.filter((o) => o.m.kind === "spot");
  const home = big.map((o) => [o.x, o.y]);
  for (let round = 0; round < 12; round++) {
    let moved = false;
    for (let i = 0; i < big.length; i++) {
      for (let j = i + 1; j < big.length; j++) {
        const a = big[i];
        const b = big[j];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let gap = Math.hypot(dx, dy);
        if (gap >= APART - 0.5) continue;
        if (gap < 0.5) {
          dx = 1;
          dy = 0.3 * (j - i);
          gap = Math.hypot(dx, dy);
        }
        const push = (APART - gap) / gap;
        const held = a.m.id === first ? 0 : 0.5;
        a.x -= dx * push * held;
        a.y -= dy * push * held;
        b.x += dx * push * (1 - held);
        b.y += dy * push * (1 - held);
        moved = true;
      }
    }
    if (!moved) break;
  }
  big.forEach((o, i) => {
    const [hx, hy] = home[i];
    const off = Math.hypot(o.x - hx, o.y - hy);
    if (off <= STRAY) return;
    o.x = hx + ((o.x - hx) * STRAY) / off;
    o.y = hy + ((o.y - hy) * STRAY) / off;
  });

  const around = (x: number, y: number, r: number): Box => [x - r, y - r, x + r, y + r];
  const taken: Box[] = [...blocked, ...big.map((o) => around(o.x, o.y, HALF.spot))];
  const out: Placed[] = [];
  for (const { m, x, y } of on) {
    const r = HALF[m.kind];
    const w = m.name.length * 6.7 + 8;
    if (m.kind === "room") {
      const b: Box = [x - w / 2, y - 9, x + w / 2, y + 9];
      if (hits(taken, b)) continue;
      taken.push(b);
      out.push({ id: m.id, x, y, side: "r" });
      continue;
    }
    if (m.kind === "small") {
      if (hits(taken, around(x, y, r))) continue;
      taken.push(around(x, y, r));
      out.push({ id: m.id, x, y, side: null });
      continue;
    }
    const sides: [Side, Box][] = [
      ["r", [x + r + 2, y - 9, x + r + w, y + 9]],
      ["l", [x - r - w, y - 9, x - r - 2, y + 9]],
      ["b", [x - w / 2, y + r + 1, x + w / 2, y + r + 18]],
      ["t", [x - w / 2, y - r - 18, x + w / 2, y - r - 1]],
    ];
    const free = sides.find(([, b]) => b[0] > 4 && b[2] < st.w - 4 && !hits(taken, b));
    if (free) taken.push(free[1]);
    out.push({ id: m.id, x, y, side: free?.[0] ?? null });
  }
  return out;
}
