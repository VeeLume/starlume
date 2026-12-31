// The overlay's course as data: what it shows of the way to the target. The
// ground ahead is worked out here without a canvas, so it can be tested.

import type { Ahead, Approach, Height, OverlayNavView, Stop } from "$lib/bindings";
import { clock, closeBy, far, turn } from "$lib/maps/star/flight";

/** Its width, px of the reference screen (spots.ts). */
export const WIDE = 680;

export interface BrakeShown {
  label: string;
  value: string;
  tone: "calm" | "soon" | "now";
}

/** Ground so near the target is where one lands, m, */
const LANDS = 1_000;
/** unless one is into it sooner than this, s. */
const PULL_UP = 15;
/** Led down to the target one flies at the ground before it, and levels off in
 *  time: it is in the way only sooner than this, s. */
const LED = 5;

/** How far off the ground is that the ship flies into, m; `null` while its way
 *  is clear, or ends where it is to land. `led`: the way down is shown. */
export function groundIn(view: OverlayNavView, led = true): number | null {
  const hits = view.ahead?.hits ?? null;
  if (hits === null || !view.way) return null;
  const { distance, arrival } = view.way;
  // Flying elsewhere, any ground is in the way.
  if (arrival === null || arrival <= 0) return hits;
  const { phase } = view.approach ?? {};
  if (led && (phase === "down" || phase === "in") && hits / (distance / arrival) > LED) return null;
  const lands = hits > distance - Math.max(LANDS, view.sure ?? 0);
  return lands && hits / (distance / arrival) > PULL_UP ? null : hits;
}

/** The braking figure comes up so long before it is time, s. */
const BRAKE_FROM = 30;

/** The braking figure: the time until then, and the word once it is time.
 *  `null` while there is time enough. */
export function brakeOf(stop: Stop | null): BrakeShown | null {
  if (stop?.brake === "later" && (stop.inS === null || stop.inS > BRAKE_FROM)) return null;
  switch (stop?.brake) {
    case "now":
      return { label: "stops in", value: far(stop.way), tone: "now" };
    case "soon":
      return { label: "brake in", value: clock(stop.inS ?? 0), tone: "soon" };
    case "later":
      return { label: "brake in", value: clock(stop.inS ?? 0), tone: "calm" };
    default:
      return null;
  }
}

export interface HeightShown {
  value: string;
  /** Which way to go; `null`: one is there, or nearly. */
  go: "up" | "down" | null;
}

/** Whole kilometres, and halves further down. */
const high = (m: number): string => (m < 995 ? `${Math.max(0, Math.round(m / 10) * 10)} m` : `${Math.round(m / 100) / 10} km`);

/** The height to travel at, or the target's once it is time to go down. */
export function heightOf(height: Height | null): HeightShown | null {
  if (!height) return null;
  return { value: high(height.high), go: height.go === "stay" ? null : height.go === "land" ? "down" : height.go };
}

/** The countdown to the way down comes up so long before, s, */
const DOWN_FROM = 60;
/** and turns urgent, s. */
const DOWN_SOON = 10;
/** So far off the angle to fly one is told, degrees. */
const OFF = 5;

/** The time until one has to go down; `null` while there is time enough. */
export function countOf(view: OverlayNavView): BrakeShown | null {
  const inS = view.approach?.phase === "ahead" ? view.approach.inS : null;
  if (inS === null || (inS > DOWN_FROM && view.height?.go !== "land")) return null;
  return { label: "go down in", value: clock(Math.max(0, inS)), tone: inS < DOWN_SOON ? "soon" : "calm" };
}

export interface DownShown {
  /** How steep to fly; `off`: flatter or steeper than the ship does. */
  angle: string;
  off: "up" | "down" | null;
  /** The fastest it still stops from. */
  speed: { label: string; value: string };
  fast: boolean;
  /** It is time and the ship does not go down yet. */
  go: boolean;
}

/** How to fly down, while one does. No angle: the target is behind. */
export function downOf(a: Approach | null): DownShown | null {
  if (!a || a.phase === "ahead") return null;
  const angle = a.angle ?? 0;
  const [to, flown] = [Math.round(angle), a.flown ?? angle];
  const off = a.angle === null ? 0 : angle - flown;
  return {
    angle: a.angle === null ? "–" : to === 0 ? "Level" : `${Math.abs(to)}° ${to > 0 ? "down" : "up"}`,
    off: Math.abs(off) <= OFF ? null : off > 0 ? "down" : "up",
    speed: a.speed === null ? { label: "speed", value: "Any" } : { label: "at most", value: `${Math.floor(a.speed / 10) * 10} m/s` },
    fast: a.fast,
    go: a.phase === "down" && flown < angle / 3 && angle > 10,
  };
}

/** How high over the ground: to the metre when it matters. */
export const overOf = (m: number): string => (m < 100 ? `${Math.round(m)} m` : far(m));

export const nearOf = (view: OverlayNavView): boolean => closeBy(view.way, view.sure);

/** Which way the arrow points, degrees to the right; `null`: none to show. */
export const arrowOf = (view: OverlayNavView): number | null => (nearOf(view) ? null : (view.way?.turn ?? null));

/** The one thing to read first. */
export function leadOf(view: OverlayNavView): string {
  if (!view.way) return view.elsewhere ? "On another body" : "Position not known";
  if (view.stop?.brake === "there") return "There";
  if (nearOf(view)) return "Close by";
  const { turn: deg } = view.way;
  return deg === null ? "–" : Math.abs(deg) < 1.5 ? "Ahead" : turn(deg);
}

/** How far off the distance may be, without its unit where it is the same. */
export function sureOf(distance: number, sure: number | null): string {
  if (sure === null) return "to go";
  const both = distance >= 995 && sure >= 995;
  return `give or take ${both ? far(sure).replace(" km", "") : far(sure)}`;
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

/** The way down in a box `w` by `h`, the ship at its left edge. */
export function descentOf(a: Approach, to: number, w: number, h: number): { ground: string; path: string; ship: string; target: number } {
  const n = a.ground.length;
  const low = Math.min(...a.ground);
  const top = Math.max(a.path[0], ...a.path, low + LEAST);
  const pad = h * 0.08;
  const at = (v: number) => Math.round(v * 10) / 10;
  const line = (heights: number[]) => heights.map((m, i) => `${i ? "L" : "M"}${at((i / (n - 1)) * w)} ${at(h - pad - ((m - low) / (top - low)) * (h - 2 * pad))}`).join("");
  return { ground: `${line(a.ground)}L${w} ${h}L0 ${h}Z`, path: line(a.path), ship: line(a.ship), target: at(Math.min(1, to / (a.step * (n - 1))) * (w - 2) + 1) };
}

const hills = (i: number) => 180 + 140 * Math.sin(i / 5) + 70 * Math.sin(i / 2.3 + 1) + (i > 24 && i < 36 ? 620 * Math.sin(((i - 24) / 12) * Math.PI) : 0);
const points = Array.from({ length: 49 }, (_, i) => i);
const flown = (i: number) => 950 - i * 6;
/** Where that way meets the mountain. */
const MEETS = points.findIndex((i) => flown(i) <= hills(i));

/** What the Overlay page's picture shows: on the way there. */
export const EXAMPLE: OverlayNavView = {
  name: "Sunset Mesa",
  height: { high: 2_000, go: "up" },
  way: { distance: 18_400, bearing: 74, turn: 14, arrival: 67 },
  stop: { brake: "later", inS: 48, way: 5_200 },
  ahead: {
    step: 400,
    ground: points.map(hills),
    peaks: points.map((i) => hills(i) + 60 + 50 * Math.sin(i / 3)),
    ship: points.map(flown),
    hits: null,
  },
  approach: null,
  sure: 1_600,
  elsewhere: false,
};

const slope = (i: number) => 420 + 160 * Math.sin(i / 4) + 90 * Math.sin(i / 1.7 + 1) + (i > 14 && i < 26 ? 1_900 * Math.sin(((i - 14) / 12) * Math.PI) : 0) - i * 6;
const GATE_AT = 44;
/** The same with a mountain in the way, */
export const EXAMPLE_AHEAD: OverlayNavView = { ...EXAMPLE, ahead: { ...EXAMPLE.ahead!, hits: 400 * MEETS } };
/** and close before it. */
export const EXAMPLE_PULL: OverlayNavView = {
  ...EXAMPLE,
  way: { distance: 4_600, bearing: 74, turn: 0, arrival: 17 },
  stop: { brake: "later", inS: 41, way: 900 },
  ahead: { ...EXAMPLE.ahead!, step: 40, hits: 40 * MEETS },
  sure: 60,
};
/** Time to brake for it. */
export const EXAMPLE_BRAKE: OverlayNavView = {
  ...EXAMPLE,
  way: { distance: 3_400, bearing: 74, turn: 2, arrival: 12 },
  stop: { brake: "now", inS: 0, way: 3_200 },
  height: { high: 300, go: "land" },
  sure: 60,
};

/** Going down to it. */
export const EXAMPLE_DOWN: OverlayNavView = {
  ...EXAMPLE,
  height: null,
  way: { distance: 14_400, bearing: 74, turn: 3, arrival: 48 },
  stop: { brake: "later", inS: 41, way: 1_900 },
  ahead: null,
  approach: {
    phase: "down",
    inS: null,
    angle: 27,
    flown: 36,
    speed: 380,
    fast: false,
    over: 6_100,
    step: 300,
    ground: points.map(slope),
    path: points.map((i) => (i < GATE_AT ? 6_700 - ((6_700 - 700) * i) / GATE_AT : 700 - (i - GATE_AT) * 90)),
    ship: points.map((i) => 6_700 - i * 300 * Math.tan((36 * Math.PI) / 180)),
  },
  sure: 30,
};
/** Time to go down, and it flies on level. */
export const EXAMPLE_GO: OverlayNavView = {
  ...EXAMPLE_DOWN,
  approach: { ...EXAMPLE_DOWN.approach!, flown: 1, ship: points.map(() => 6_700) },
};
