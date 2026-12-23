// Little helpers for points in space.

export type Vec = [number, number, number];

export const RAD = Math.PI / 180;
export const clamp = (v: number, lo: number, hi: number): number => Math.max(lo, Math.min(hi, v));
export const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;
/** 0 at `a`, 1 at `b`, straight in between and held outside. */
export const ramp = (v: number, a: number, b: number): number => clamp((v - a) / (b - a), 0, 1);
export const len = (v: Vec): number => Math.hypot(v[0], v[1], v[2]);
export const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const add = (a: Vec, b: Vec, k = 1): Vec => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const dot = (a: Vec, b: Vec): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export function unit(v: Vec): Vec {
  const l = len(v) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
}
export const middleOf = (points: Vec[]): Vec => {
  const sum = points.reduce<Vec>((t, p) => add(t, p), [0, 0, 0]);
  return [sum[0] / points.length, sum[1] / points.length, sum[2] / points.length];
};
/** The short way around from one angle to another, degrees. */
export const turnBetween = (a: number, b: number): number => ((((b - a) % 360) + 540) % 360) - 180;

/** A fixed number in 0..1 for a text: the same picture every time. */
export function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  h ^= h >>> 15;
  h = Math.imul(h, 2246822507);
  h ^= h >>> 13;
  h = Math.imul(h, 3266489909);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967295;
}
