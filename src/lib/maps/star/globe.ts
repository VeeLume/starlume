// The low-poly ball every planet and moon is drawn as: an icosahedron, split.
// Each facet has a fixed tone from layered noise, so a surface reads as
// ground. That ground is made up: it is for symbols, and for a globe until its
// real ground is read (relief.ts), or for good where a body has none.

import { clamp, hash, lerp, unit, type Vec } from "./vec";

export interface Ball {
  points: Vec[];
  faces: [number, number, number][];
  /** Which way each face looks. */
  normals: Vec[];
}

const balls: Ball[] = [];
export function ball(level: number): Ball {
  if (balls[level]) return balls[level];
  let made: Pick<Ball, "points" | "faces">;
  if (level === 0) {
    const t = (1 + Math.sqrt(5)) / 2;
    const corners: Vec[] = [[-1, t, 0], [1, t, 0], [-1, -t, 0], [1, -t, 0], [0, -1, t], [0, 1, t], [0, -1, -t], [0, 1, -t], [t, 0, -1], [t, 0, 1], [-t, 0, -1], [-t, 0, 1]]; // prettier-ignore
    const faces: Ball["faces"] = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]]; // prettier-ignore
    made = { points: corners.map(unit), faces };
  } else {
    const from = ball(level - 1);
    const points = [...from.points];
    const halves = new Map<string, number>();
    const half = (a: number, b: number): number => {
      const key = a < b ? `${a}_${b}` : `${b}_${a}`;
      let at = halves.get(key);
      if (at === undefined) {
        const [p, q] = [points[a], points[b]];
        at = points.push(unit([p[0] + q[0], p[1] + q[1], p[2] + q[2]])) - 1;
        halves.set(key, at);
      }
      return at;
    };
    const faces = from.faces.flatMap(([a, b, c]): Ball["faces"] => {
      const [x, y, z] = [half(a, b), half(b, c), half(c, a)];
      return [[a, x, z], [b, y, x], [c, z, y], [x, y, z]]; // prettier-ignore
    });
    made = { points, faces };
  }
  const normals = made.faces.map(([a, b, c]) => {
    const [p, q, r] = [made.points[a], made.points[b], made.points[c]];
    return unit([p[0] + q[0] + r[0], p[1] + q[1] + r[1], p[2] + q[2] + r[2]]);
  });
  return (balls[level] = { ...made, normals });
}

function noise(seed: string, x: number, y: number, z: number): number {
  const [X, Y, Z] = [Math.floor(x), Math.floor(y), Math.floor(z)];
  const soft = (v: number) => v * v * (3 - 2 * v);
  const [a, b, c] = [soft(x - X), soft(y - Y), soft(z - Z)];
  const at = (i: number, j: number, l: number) => hash(`${seed}${X + i},${Y + j},${Z + l}`);
  const layer = (l: number) => lerp(lerp(at(0, 0, l), at(1, 0, l), a), lerp(at(0, 1, l), at(1, 1, l), a), b);
  return lerp(layer(0), layer(1), c);
}

const grounds = new Map<string, number[]>();
/** How light each face of a body's ball is, 0 to 1. */
export function ground(id: string, level: number): number[] {
  const key = `${id}|${level}`;
  let tones = grounds.get(key);
  if (!tones) {
    tones = ball(level).normals.map((n, i) => {
      let [v, size, often] = [0, 0.5, 1.7];
      for (let o = 0; o < 4; o++) {
        v += size * noise(id + o, n[0] * often, n[1] * often, n[2] * often);
        size *= 0.55;
        often *= 2.1;
      }
      return clamp((v - 0.28) / 0.42, 0, 1) + (hash(id + i) - 0.5) * 0.07;
    });
    grounds.set(key, tones);
  }
  return tones;
}
