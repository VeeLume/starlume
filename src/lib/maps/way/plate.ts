// The overlay's navigation plate as data: what it shows of the way to the
// target. The overlay window (NavHud) and the Overlay page's preview
// (NavPreview) draw the same plate from it. The ground ahead is worked out
// here without a canvas, so it can be tested.

import type { Ahead, OverlayNavView, Stop } from "$lib/bindings";
import { clock, closeBy, far, turn } from "$lib/maps/star/flight";

/** The plate's spot on a 2560x1440 screen: low in the middle, under where
 *  one looks while flying. overlay.rs keeps the same area clear (LAYER_AREAS). */
export const REF = { w: 2560, h: 1440 };
export const SPOT = { x: 940, y: 1140, w: 680 };

/** What a player can put on the plate besides turn and distance. */
export const NAV_FACTS = [
  { id: "arrival", label: "Arrival" },
  { id: "brake", label: "When to brake" },
  { id: "ground", label: "Ground ahead" },
] as const;

export interface BrakeShown {
  label: string;
  value: string;
  tone: "calm" | "soon" | "now";
}

/** The braking figure: the time until then, and the word once it is time. */
export function brakeOf(stop: Stop | null): BrakeShown {
  switch (stop?.brake) {
    case "now":
      return { label: "Stops in", value: far(stop.way), tone: "now" };
    case "soon":
      return { label: "Brake in", value: clock(stop.inS ?? 0), tone: "soon" };
    case "later":
      return { label: "Brake in", value: stop.inS === null ? "–" : clock(stop.inS), tone: "calm" };
    default:
      return { label: "Brake in", value: "–", tone: "calm" };
  }
}

export const nearOf = (view: OverlayNavView): boolean => closeBy(view.way, view.sure);

/** Which way the arrow points, degrees to the right; `null`: none to show. */
export const arrowOf = (view: OverlayNavView): number | null => (nearOf(view) ? null : (view.way?.turn ?? null));

/** The one thing to read first. */
export function leadOf(view: OverlayNavView): string {
  if (!view.way) return view.elsewhere ? "On another body" : "Position not known";
  if (view.stop?.brake === "there") return "There";
  if (nearOf(view)) return "Close by";
  return view.way.turn === null ? "–" : turn(view.way.turn);
}

/** The ground ahead in a box `w` by `h`, the ship at its left edge. */
export interface Profile {
  /** SVG paths: the ground, what may stand beside the way, the ship's way. */
  ground: string;
  peaks: string;
  ship: string;
  /** Where the ship meets the ground, from the left. */
  hit: { x: number; y: number } | null;
  /** From the left: where to brake, and the target. */
  brake: number | null;
  target: number | null;
  /** How far ahead the box reaches, m. */
  reach: number;
}

/** At least so many metres from its foot to its top, so that flat ground
 *  looks flat. */
const LEAST = 400;

export function profileOf(ahead: Ahead, view: OverlayNavView, w: number, h: number): Profile {
  const n = ahead.ground.length;
  const reach = ahead.step * (n - 1);
  const low = Math.min(...ahead.ground);
  const start = ahead.ship[0];
  // The ground and the ship fit; where it climbs out of the box is no matter.
  const top = Math.max(start, ...ahead.peaks, low + LEAST);
  const pad = h * 0.08;
  const x = (i: number) => (i / (n - 1)) * w;
  const y = (m: number) => Math.min(h, Math.max(0, h - pad - ((m - low) / (top - low)) * (h - 2 * pad)));
  const at = (v: number) => Math.round(v * 10) / 10;
  const line = (heights: number[]) => heights.map((m, i) => `${i ? "L" : "M"}${at(x(i))} ${at(y(m))}`).join("");
  const area = (heights: number[]) => `${line(heights)}L${w} ${h}L0 ${h}Z`;
  const along = (m: number | null): number | null => (m === null || m < 0 || m > reach ? null : (m / reach) * w);
  // The target and the braking point are on this line only when one flies there.
  const to = view.way && view.way.arrival !== null ? view.way.distance : null;
  const brake = to !== null && view.stop && view.stop.brake !== "now" ? to - view.stop.way : null;
  const hit = ahead.hits === null ? null : Math.min(n - 1, Math.round(ahead.hits / ahead.step));
  return {
    ground: area(ahead.ground),
    peaks: area(ahead.peaks),
    ship: line(ahead.ship),
    hit: hit === null ? null : { x: at(x(hit)), y: at(y(ahead.ship[hit])) },
    brake: along(brake),
    target: along(to),
    reach,
  };
}

const hills = (i: number) => 180 + 140 * Math.sin(i / 5) + 70 * Math.sin(i / 2.3 + 1) + (i > 24 && i < 36 ? 260 * Math.sin(((i - 24) / 12) * Math.PI) : 0);
const points = Array.from({ length: 49 }, (_, i) => i);

/** What the Overlay page's preview shows. */
export const EXAMPLE: OverlayNavView = {
  name: "Sunset Mesa",
  way: { distance: 11_800, bearing: 74, turn: 14, arrival: 43 },
  stop: { brake: "later", inS: 24, way: 5_200 },
  ahead: {
    step: 270,
    ground: points.map(hills),
    peaks: points.map((i) => hills(i) + 60 + 50 * Math.sin(i / 3)),
    ship: points.map((i) => 1_150 - i * 6),
    hits: null,
  },
  sure: 1_600,
  elsewhere: false,
};
