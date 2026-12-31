// The overlay's stopping distances as data.

import type { Stops } from "$lib/bindings";

export type Side = keyof Stops;
/** As near the shortest as this is as good. */
const AS_GOOD = 1.02;

/** The sides the ship stops soonest with. */
export function soonest(view: Stops): Side[] {
  const sides = Object.keys(view) as Side[];
  const least = Math.min(...sides.map((s) => view[s]));
  return sides.filter((s) => view[s] <= least * AS_GOOD);
}

const WORDS: Record<Side, string> = {
  tail: "tail first",
  nose: "nose first",
  left: "left side first",
  right: "right side first",
  bottom: "downwards",
  top: "upwards",
};

/** The shortest way, and which side takes it. */
export function bestOf(view: Stops): { way: number; word: string } {
  const best = soonest(view);
  const side = (Object.keys(WORDS) as Side[]).find((s) => best.includes(s)) ?? "nose";
  const either = side === "left" && best.includes("right");
  return { way: view[side], word: either ? "either side first" : WORDS[side] };
}

/** Every side's way without its unit: they are all in the shortest one's. */
export function sidesOf(view: Stops): Record<Side, string> {
  const km = Math.min(...Object.values(view)) >= 995;
  const of = (m: number) => (km ? (m / 1000).toFixed(m < 99_500 ? 1 : 0) : String(Math.round(m / 10) * 10));
  return Object.fromEntries(Object.entries(view).map(([side, m]) => [side, of(m)])) as Record<Side, string>;
}

/** What the page's picture shows: a Drake Marauder at 500 m/s. */
export const EXAMPLE: Stops = { nose: 3189, tail: 1037, left: 1822, right: 1822, top: 2834, bottom: 1822 };
