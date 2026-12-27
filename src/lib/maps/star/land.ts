// The ground around one place, for zooming in on it from its globe: squares
// of heights with the place in the middle, each half as wide as the one
// before and so twice as fine (`Land` in Rust). A place has a frame of its
// own: metres, z up, x and y along the ground.

import { add, clamp, dot, len, type Vec } from "./vec";

export interface Land {
  side: number;
  /** Where the place is, m from the body's middle, and which way its own
   *  axes point; in the body's frame. */
  at: Vec;
  axes: [Vec, Vec, Vec];
  /** The body's, m. */
  radius: number;
  /** From the middle of the first square to its edge, m. */
  reach: number;
  /** Of every square what 0 and 65535 stand for, m over the place's own
   *  distance from the body's middle. */
  spans: [number, number][];
  heights: Uint16Array;
}

/** Out of the bytes Rust packs (`Land::packed`); none: it stands on no ground. */
export function landOf(bytes: ArrayBuffer): Land | null {
  if (!bytes.byteLength) return null;
  const [side, squares] = new Uint32Array(bytes, 0, 2);
  const n = new Float64Array(bytes, 8, 14);
  const spans = new Float32Array(bytes, 120, squares * 2);
  return {
    side,
    at: [n[0], n[1], n[2]],
    axes: [0, 1, 2].map((j): Vec => [n[3 + j], n[6 + j], n[9 + j]]) as Land["axes"],
    radius: n[12],
    reach: n[13],
    spans: Array.from({ length: squares }, (_, k) => [spans[k * 2], spans[k * 2 + 1]]),
    heights: new Uint16Array(bytes, 120 + squares * 8, squares * side * side),
  };
}

/** A way in the body's frame as the place sees it, and back. */
export const inPlace = (l: Pick<Land, "axes">, v: Vec): Vec => [dot(l.axes[0], v), dot(l.axes[1], v), dot(l.axes[2], v)];
export const onBody = (l: Pick<Land, "axes">, p: Vec): Vec => add(add(add([0, 0, 0], l.axes[0], p[0]), l.axes[1], p[1]), l.axes[2], p[2]);

/** The ground straight above or below a point of the place's flat plane, in
 *  the place's frame: from the finest square that has it. */
export function groundAt(l: Land, x: number, y: number): Vec {
  const far = Math.max(Math.abs(x), Math.abs(y), 1e-6);
  const k = clamp(Math.floor(Math.log2(l.reach / far)), 0, l.spans.length - 1);
  const reach = l.reach / 2 ** k;
  const [low, high] = l.spans[k];
  const step = (v: number) => clamp(((v / reach + 1) / 2) * l.side - 0.5, 0, l.side - 1.001);
  const [u, v] = [step(x), step(y)];
  const [i, j] = [Math.floor(u), Math.floor(v)];
  const at = (a: number, b: number) => l.heights[(k * l.side + j + b) * l.side + i + a];
  const [a, b] = [u - i, v - j];
  const mean = (at(0, 0) * (1 - a) + at(1, 0) * a) * (1 - b) + (at(0, 1) * (1 - a) + at(1, 1) * a) * b;
  const over = low + (mean / 65535) * (high - low);
  const base = len(l.at);
  const from = inPlace(l, l.at);
  const way: Vec = [x + from[0], y + from[1], from[2]];
  const long = len(way);
  return add([x, y, 0], way, (base + over - long) / long);
}
