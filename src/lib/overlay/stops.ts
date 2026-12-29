// The overlay's stopping distances as data. The overlay window (StopsHud) and
// the Overlay page's preview (StopsPreview) draw the same plate from it.

import type { Stops } from "$lib/bindings";

/** On a 2560x1440 screen: low, left of the navigation plate. overlay.rs keeps
 *  the same area clear (LAYER_AREAS). */
export const REF = { w: 2560, h: 1440 };
export const SPOT = { x: 640, y: 1140, w: 280 };

export type Side = keyof Stops;
/** As near the shortest as this is as good. */
const AS_GOOD = 1.02;

/** The sides the ship stops soonest with. */
export function soonest(view: Stops): Side[] {
  const sides = Object.keys(view) as Side[];
  const least = Math.min(...sides.map((s) => view[s]));
  return sides.filter((s) => view[s] <= least * AS_GOOD);
}

/** What the preview shows: a Drake Marauder at 500 m/s. */
export const EXAMPLE: Stops = { nose: 3189, tail: 1037, left: 1822, right: 1822, top: 2834, bottom: 1822 };
