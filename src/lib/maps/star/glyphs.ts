// The map's symbols (UX board "Map: icons"): drawn for Starlume in the shape
// of the game's own map markers, so a station reads as a station. A 16-unit
// box around 0,0; `fill` is the solid part, `line` the drawn one.

import type { OutpostKind } from "$lib/bindings";
import { isBody, type Node } from "./atlas";

export type GlyphId = "station" | "gateway" | "city" | "rock" | "array" | "lagrange" | "body" | OutpostKind;

export const GLYPH: Record<GlyphId, { fill: string; line: string }> = {
  station: {
    line: "M-4.7-5.1C-2.6-7.1 2.2-4.2 4.4-1.2S6.8 4.2 5.1 5.1C3.1 6.5-1.8 3.9-4 .9S-6.4-3.7-4.7-5.1ZM-3.6 3.8-1 1.1M2.2-2.1 6.4-6.4M4-7.6 7.6-4",
    fill: "M-7.6 2.7-6.4 1.5-1.5 6.4-2.7 7.6ZM-6.6 5.4-5.4 6.6-6.9 8-8 6.9Z",
  },
  gateway: {
    line: "M-4.6 4.2A6.6 6.6 0 1 1 4.6 4.2",
    fill: "M0-3.2.9 1 4.4 5V7L2 5.9 1.1 8 0 6.7-1.1 8-2 5.9-4.4 7V5L-.9 1Z",
  },
  city: { line: "", fill: "M-7 5.5V.9L-1.8-1V5.5ZM-.7 5.5V-6L3.4-4V5.5ZM4.5 5.5V-.4H7V5.5Z" },
  rock: {
    line: "",
    fill: "M-3.6-1.9-1.7-4 1.7-4.6 4.4-2.3 4.9 1.7 1 3.9-3.6 1.1ZM-3.1 2.8-1.4 3.9-2.2 6.2-4.9 5.9V3.5ZM-6.2-4.7-5.1-5.8-3.8-4.2-5.4-3.2-6.6-3.9ZM4.3-4.7 4.6-6.1 6.4-6.2 6.9-4.4 5.2-3.7Z",
  },
  array: {
    line: "M-6.4-1A6.6 6.6 0 0 1-.6-6.9M-3.6-1.4A3.4 3.4 0 0 1-1-4.1M-.8-1.4 1.8.9",
    fill: "M4.3-3.6A5.4 5.4 0 0 1-3 4ZM-4.4 7.4 5 5.6V7.4Z",
  },
  lagrange: { line: "M-4 0H4M0-4V4", fill: "" },
  body: { line: "", fill: "M-5 0A5 5 0 1 1 5 0 5 5 0 1 1-5 0Z" },
  camp: { line: "", fill: "M-6-5.4H6V1.4L4.4-.2V-3.8H-4.4V-.2L-6 1.4ZM-7 5.6-3 1.6H3L7 5.6H4.6L2.2 3.2H-2.2L-4.6 5.6Z" },
  mining: { line: "M0-3V7", fill: "M-7-1.6C-5-7.6 5-7.6 7-1.6 4-4.4-4-4.4-7-1.6Z" },
  security: { line: "", fill: "M-5.4-5.6H5.4V1.2C5.4 4 2 6.2 0 7.2-2 6.2-5.4 4-5.4 1.2Z" },
  industry: { line: "", fill: "M-6.4 6V-1.4L-3.4-.4V2L1.2-1.4V2L5.8-1.4V6ZM-6.4-3V-5.4L-3.4-4.4V-2Z" },
  aid: { line: "", fill: "M-2-6.4H2V-2H6.4V2H2V6.4H-2V2H-6.4V-2H-2Z" },
  research: { line: "M-2-6.4V-1.4L-5.4 5.6H5.4L2-1.4V-6.4M-3.4-6.4H3.4", fill: "M-3 2.2H3L4.8 5.4H-4.8Z" },
  onyx: { line: "M-5.8-4.6H5.8", fill: "M-5.8-2.4H5.8L0 6.6Z" },
  laser: {
    line: "M0-5.2A5.2 5.2 0 1 1 0 5.2 5.2 5.2 0 1 1 0-5.2M0-7.8V-3M0 3V7.8M-7.8 0H-3M3 0H7.8",
    fill: "M-1.4 0A1.4 1.4 0 1 1 1.4 0 1.4 1.4 0 1 1-1.4 0Z",
  },
  derelict: { line: "M-4.6-4.6 4.6 4.6M4.6-4.6-4.6 4.6", fill: "" },
};

/** What each kind of outpost is called, in the order of the globe's buttons. */
export const OUTPOST: Record<OutpostKind, { one: string; many: string }> = {
  camp: { one: "Settlement", many: "Settlements" },
  mining: { one: "Mining outpost", many: "Mining outposts" },
  security: { one: "Security post", many: "Security posts" },
  industry: { one: "Industry site", many: "Industry sites" },
  onyx: { one: "Onyx facility", many: "Onyx facilities" },
  aid: { one: "Aid shelter", many: "Aid shelters" },
  research: { one: "Research outpost", many: "Research outposts" },
  laser: { one: "Laser site", many: "Laser sites" },
  derelict: { one: "Derelict outpost", many: "Derelict outposts" },
};
export const OUTPOSTS = Object.keys(OUTPOST) as OutpostKind[];

export function glyphOf(n: Node): GlyphId {
  if (isBody(n)) return "body";
  if (n.kind === "outpost") return n.outpost ?? "camp";
  return n.kind === "marker" || n.kind === "planet" || n.kind === "moon" ? "lagrange" : n.kind;
}

/** Bases in Stanton's belt are for mining, elsewhere they are anything. */
export const rocksOf = (system: string): string => (system === "Stanton" ? "Mining bases" : "Asteroid bases");

export function kindName(n: Node): string {
  switch (n.kind) {
    case "planet":
      return "Planet";
    case "moon":
      return "Moon";
    case "gateway":
      return "Jump point";
    case "city":
      return "City";
    case "station":
      return "Station";
    case "lagrange":
      return "Lagrange point";
    case "array":
      return "Comm array";
    case "marker":
      return "Orbital marker";
    case "outpost":
      return OUTPOST[n.outpost ?? "camp"].one;
    case "rock":
      if (/^Mining Base/.test(n.name)) return "Mining base";
      return /Breaker/.test(n.name) ? "Breaker station" : "Asteroid base";
  }
}
