// What a place looks like in the finder: a planet or moon as the Map's ball, a
// belt or a Lagrange point as a rock, both in their planet's hue. Stand-ins:
// sc-projector will draw the places as they are. Its pictures then take the
// place of `artOf` in PlacePicture.svelte, by the same star map entries.

import type { AreaView, PlaceNodeView, PlaceSystemView } from "$lib/bindings";
import type { Atlas } from "$lib/maps/star/atlas";
import { ball, ground } from "$lib/maps/star/globe";
import { clamp, dot, hash, unit, type Vec } from "$lib/maps/star/vec";

export interface Picture {
  /** The body's star map entry; for the rocks one picture per hue. */
  id: string;
  name: string;
  kind: "body" | "rock";
  hue: string;
}

const NO_HUE = "--muted-foreground";

/** The pictures of places, by the star map (their hues) and the finder's tree
 *  (which planet the points of "HUR L1" are at). */
export function picturesBy(atlas: Atlas | null, systems: PlaceSystemView[]) {
  const planets = new Map<string, string>();
  const walk = (n: PlaceNodeView, up: PlaceNodeView | null) => {
    if (n.kind === "lpoint" && up) planets.set(n.name.split(" ")[0], up.id);
    for (const c of n.children) walk(c, n);
  };
  for (const s of systems) for (const n of s.nodes) walk(n, null);

  const rock = (name: string, hue: string): Picture => ({ id: hue, name, kind: "rock", hue });
  function of(p: { id: string; name: string }): Picture | null {
    const node = atlas?.nodes.get(p.id);
    if (node && (node.kind === "planet" || node.kind === "moon")) return { id: p.id, name: p.name, kind: "body", hue: node.hue };
    const planet = /^\S+ L\d/.test(p.name) ? planets.get(p.name.split(" ")[0]) : undefined;
    return planet ? rock(p.name, atlas?.nodes.get(planet)?.hue ?? NO_HUE) : null;
  }
  return {
    /** A place of the tree; a body without its entry read yet is grey. */
    node: (n: PlaceNodeView): Picture =>
      of(n) ?? (n.kind === "body" ? { id: n.id, name: n.name, kind: "body", hue: NO_HUE } : rock(n.name, NO_HUE)),
    /** Everywhere these areas are, one picture for each look: the bodies and
     *  belts by name, then the Lagrange points. */
    areas(areas: AreaView[]): Picture[] {
      const out = new Map<string, Picture>();
      const found = areas.map((a) => ({ a, pics: a.places.flatMap((p) => of(p) ?? []) }));
      const add = (p: Picture) => out.has(p.id) || out.set(p.id, p);
      for (const { a, pics } of found) (pics.length ? pics.filter((p) => p.kind === "body") : [rock(a.name, NO_HUE)]).forEach(add);
      for (const { pics } of found) pics.filter((p) => p.kind === "rock").forEach(add);
      return [...out.values()];
    },
  };
}

const LIGHT = unit([-0.45, 0.62, 0.64]);
/** Shades of the hue; a facet takes the nearest, so a picture is a few paths. */
const SHADES = 14;

export interface Shade {
  d: string;
  /** Percent of the hue over the dark. */
  tone: number;
}
const drawn = new Map<string, Shade[]>();
/** A picture's facets in a 100 by 100 box, by shade. */
export function artOf(p: Picture): Shade[] {
  const key = `${p.kind}|${p.id}`;
  let art = drawn.get(key);
  if (!art) drawn.set(key, (art = p.kind === "body" ? draw(p.id, 2, () => 1) : draw(p.id, 1, dent(p.id))));
  return art;
}

/** How far a rock's surface lies from its middle, smoothly uneven. */
function dent(seed: string): (v: Vec) => number {
  const [a, b, c] = [0, 1, 2].map((i) => hash(seed + i) * 6.28);
  return ([x, y, z]) => 0.86 + 0.1 * Math.sin(3 * x + a) + 0.08 * Math.sin(4 * y + b) + 0.06 * Math.sin(5 * z + c);
}

function draw(seed: string, level: number, reach: (v: Vec) => number): Shade[] {
  const { points, faces } = ball(level);
  const tones = ground(seed, level);
  const turn = hash(seed) * 6.28;
  const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
  const at = points.map((v): Vec => {
    const r = reach(v);
    return [(v[0] * cos - v[2] * sin) * r, v[1] * r, (v[0] * sin + v[2] * cos) * r];
  });
  const by = new Map<number, string>();
  faces.forEach((face, i) => {
    const [p, q, r] = face.map((k) => at[k]);
    const [u, v] = [q, r].map((x): Vec => [x[0] - p[0], x[1] - p[1], x[2] - p[2]]);
    let n = unit([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
    if (dot(n, p) < 0) n = [-n[0], -n[1], -n[2]];
    if (n[2] < 0) return;
    const lit = Math.max(0, dot(n, LIGHT));
    const shade = clamp(Math.round((0.14 + 0.72 * lit + (tones[i] - 0.5) * 0.16 * (0.4 + lit)) * SHADES), 0, 12);
    const d = `M${[p, q, r].map((c) => `${(50 + c[0] * 49).toFixed(1)} ${(50 - c[1] * 49).toFixed(1)}`).join("L")}Z`;
    by.set(shade, (by.get(shade) ?? "") + d);
  });
  return [...by].map(([shade, d]) => ({ d, tone: 14 + shade * 6.5 }));
}
