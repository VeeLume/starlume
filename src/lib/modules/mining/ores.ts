// A rock's mix in the order it is shown, each ore in its colour (`$lib/ores`).

import type { AreaView } from "$lib/bindings";
import { hasHue, oreHue, oreName } from "$lib/ores";
import { int } from "./format";

/** The part of a rock that is not ore. */
export const INERT_HUE = "color-mix(in oklab, var(--muted-foreground) 42%, var(--background))";

/** A rock type's: of the ore it is named after, else of the one it has most of. */
export const rockHue = (rock: string, main: string): string => oreHue(hasHue(rock) ? rock : main);

export interface Part {
  name: string;
  /** Percent of the rock. */
  percent: number;
  quality: number | null;
  inert: boolean;
  hue: string;
}

/** What a rock is made of, one part per ore and quality: two qualities of an
 *  ore are two things to sell, so they are never one part. The ore there is
 *  most of comes first, its largest part leading, and what is not ore last. */
export function partsOf(rows: { name: string; percent: number; quality: number | null }[]): Part[] {
  const ores = rows
    .filter((r) => !/^inert/i.test(r.name) && r.percent > 0)
    .map((r) => ({ name: oreName(r.name), percent: r.percent, quality: r.quality, inert: false, hue: oreHue(r.name) }));
  const total = new Map<string, number>();
  for (const o of ores) total.set(o.name, (total.get(o.name) ?? 0) + o.percent);
  ores.sort((a, b) => (total.get(b.name) ?? 0) - (total.get(a.name) ?? 0) || a.name.localeCompare(b.name) || b.percent - a.percent);
  const rest = 100 - ores.reduce((t, o) => t + o.percent, 0);
  return rest > 0.05 ? [...ores, { name: "Inert", percent: rest, quality: null, inert: true, hue: INERT_HUE }] : ores;
}

/** Every ore that spawns in some rock, by name. */
export const spawningOres = (areas: AreaView[], names: Map<string, string>): { id: string; name: string }[] =>
  [...new Set(areas.flatMap((a) => a.rocks.filter((r) => r.rollable).flatMap((r) => r.ores.map((o) => o.element))))]
    .map((id) => ({ id, name: oreName(names.get(id) ?? "?") }))
    .sort((a, b) => a.name.localeCompare(b.name));

/** The calculator's rock: "Quantainium, 85,833 t"; "" without one. */
export const rockLabel = (mass: number | null, type: string | null): string => (mass === null ? "" : `${type ? `${oreName(type)}, ` : ""}${int(mass)} t`);
