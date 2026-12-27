// The ground around a point of a planet or moon, for zooming in on it from
// its globe: squares of heights and colours with that point in the middle,
// each half as wide as the one before and so twice as fine (`Land` in Rust).

import { add, clamp, dot, len, sub, type Vec } from "./vec";

/** What lies on a body has a frame of its own: metres, z up, x and y along
 *  the ground. */
export interface Frame {
  /** Where that is, m from the body's middle, and which way its axes point;
   *  in the body's frame. */
  at: Vec;
  axes: [Vec, Vec, Vec];
}
/** Colours as the game has them: red, green, blue, and how much water is over
 *  it. So many side by side; 0 where they are not known. */
export interface Tints {
  tinted: number;
  tints: Uint8Array;
  /** The sea is ice. */
  frozen: boolean;
}
export interface Land extends Frame, Tints {
  side: number;
  /** The body's, m. */
  radius: number;
  /** From the middle of the first square to its edge, m. */
  reach: number;
  /** Of every square what 0 and 65535 stand for, m over the middle's own
   *  distance from the body's middle. */
  spans: [number, number][];
  heights: Uint16Array;
}

/** Out of the bytes Rust packs (`Land::packed`); none: a body without ground. */
export function landOf(bytes: ArrayBuffer): Land | null {
  if (!bytes.byteLength) return null;
  const [side, squares, tinted, frozen] = new Uint32Array(bytes, 0, 4);
  const n = new Float64Array(bytes, 16, 14);
  const spans = new Float32Array(bytes, 128, squares * 2);
  const heights = 128 + squares * 8;
  return {
    side,
    at: [n[0], n[1], n[2]],
    axes: axesIn(n.subarray(3)),
    radius: n[12],
    reach: n[13],
    spans: Array.from({ length: squares }, (_, k) => [spans[k * 2], spans[k * 2 + 1]]),
    heights: new Uint16Array(bytes, heights, squares * side * side),
    tinted,
    frozen: frozen > 0,
    tints: new Uint8Array(bytes, heights + squares * side * side * 2, squares * tinted * tinted * 4),
  };
}
/** Axes are sent as the columns of a matrix, row by row. */
export const axesIn = (n: ArrayLike<number>): Frame["axes"] => [0, 1, 2].map((j): Vec => [n[j], n[3 + j], n[6 + j]]) as Frame["axes"];

/** A way in the body's frame as the place sees it, and back. */
export const inPlace = (l: Pick<Frame, "axes">, v: Vec): Vec => [dot(l.axes[0], v), dot(l.axes[1], v), dot(l.axes[2], v)];
export const onBody = (l: Pick<Frame, "axes">, p: Vec): Vec => add(add(add([0, 0, 0], l.axes[0], p[0]), l.axes[1], p[1]), l.axes[2], p[2]);

/** A point of a frame, m from `at` as the body has it, and back. */
export const outOf = (f: Frame, at: Vec, p: Vec): Vec => add(sub(f.at, at), onBody(f, p));
export const into = (f: Frame, at: Vec, p: Vec): Vec => inPlace(f, add(sub(at, f.at), p));

/** The ground straight above or below a point of the flat plane in the middle,
 *  in the land's own frame: from the finest square that has it. */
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
