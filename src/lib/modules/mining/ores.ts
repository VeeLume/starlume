// An ore's colour, the same one on every mining page, and a rock's mix in the
// order it is shown. The colours are mixed from the kit's hues, near what the
// ore looks like. Green, amber and red stay out of it: they say how a crack
// goes.

import type { AreaView } from "$lib/bindings";
import { int, oreName } from "./format";

const mix = (a: string, share: number, b: string) => `color-mix(in oklab, var(--${a}) ${share}%, var(--${b}))`;
const [SAND, APRICOT, ROSE, TEAL, SKY] = ["hue-sand", "hue-apricot", "hue-rose", "hue-teal", "hue-sky"];
const [LIGHT, GREY, DARK] = ["foreground", "muted-foreground", "background"];

const HUES: Record<string, string> = {
  Agricium: "var(--hue-teal)",
  Aluminum: mix(SKY, 45, LIGHT),
  Aslarite: mix(ROSE, 45, SKY),
  Beryl: mix(TEAL, 50, SKY),
  Bexalite: mix(APRICOT, 50, ROSE),
  Borase: mix(SAND, 50, LIGHT),
  Copper: "var(--hue-apricot)",
  Corundum: "var(--hue-rose)",
  Gold: "var(--hue-sand)",
  Hephaestanite: mix(APRICOT, 65, DARK),
  Ice: mix(SKY, 30, LIGHT),
  Iron: mix(APRICOT, 40, GREY),
  Laranite: mix(ROSE, 65, SKY),
  Lindinium: mix(SKY, 70, TEAL),
  Ouratite: mix(SAND, 50, APRICOT),
  Quantainium: mix(TEAL, 45, SAND),
  Quartz: mix(ROSE, 40, LIGHT),
  Riccite: "var(--hue-sky)",
  Savrilium: mix(ROSE, 80, SKY),
  Silicon: mix(SKY, 45, GREY),
  Stileron: mix(TEAL, 60, LIGHT),
  Taranite: mix(SAND, 70, TEAL),
  Tin: mix(GREY, 60, LIGHT),
  Titanium: mix(SKY, 65, GREY),
  Torite: mix(APRICOT, 40, SAND),
  Tungsten: mix(GREY, 65, SAND),
};
/** The part of a rock that is not ore. */
export const INERT_HUE = mix(GREY, 42, DARK);

/** An ore's colour by any of its names ("Raw Ice", "Gold (Ore)"). */
export const oreHue = (name: string): string => HUES[oreName(name)] ?? "var(--muted-foreground)";
/** A rock type's: of the ore it is named after, else of the one it has most of. */
export const rockHue = (rock: string, main: string): string => oreHue(oreName(rock) in HUES ? rock : main);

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
