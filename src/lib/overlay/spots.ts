// The pieces of the overlay, where each stands and how large it is. The
// overlay window (/hud) and the Overlay page's pictures place them alike.
// overlay.rs has the same places (SPOTS): a window over them hides the overlay.

import type { AppSettings, OverlaySize } from "$lib/bindings";

/** Every figure here is in px of this screen: a piece is scaled by the
 *  screen's height and stands off its middle, as the game's HUD does. */
export const REF = { w: 2560, h: 1440 };

export type SpotId = "rock" | "laser" | "course" | "stops" | "needs" | "warnings";

/** Rock: right of the game's SCAN RESULTS. Laser: left of the cargo list's ore
 *  names (they start at 1885) and under the arc's foot. Course: low in the
 *  middle, under where one looks while flying. Stops: left of it. Needs: right
 *  below the game's own status cards, which end at 1375. Warnings, by the
 *  middle of their top edge: clear of the crosshair and of a cockpit's own
 *  warnings below it. */
export const SPOTS: Record<SpotId, { x: number; y: number; w: number; h: number }> = {
  rock: { x: 2160, y: 470, w: 340, h: 340 },
  laser: { x: 1682, y: 1004, w: 200, h: 120 },
  course: { x: 940, y: 1140, w: 680, h: 230 },
  stops: { x: 636, y: 1140, w: 280, h: 180 },
  needs: { x: 57, y: 1384, w: 220, h: 44 },
  warnings: { x: 1280, y: 236, w: 560, h: 104 },
};

const SCALES: Record<OverlaySize, number> = { small: 0.85, normal: 1, large: 1.15 };
export const SIZES: { value: OverlaySize; label: string }[] = [
  { value: "small", label: "Small" },
  { value: "normal", label: "Normal" },
  { value: "large", label: "Large" },
];

export type Places = AppSettings["overlay_places"];

/** The shade reaches so far around a piece. */
const SHADE = 14;

export const scaleOf = (id: SpotId, places: Places): number => SCALES[places?.[id]?.size ?? "normal"];

/** How far a piece stands right of its `at`. */
const inset = (id: SpotId, w: number) => (id === "warnings" ? w / 2 : 0);

/** Where a piece stands on a screen, px, and how large its px are. It stays on
 *  the screen: made larger at an edge it moves in. The warnings' `left` is
 *  their middle. */
export function spotOf(id: SpotId, places: Places, screen: { w: number; h: number }): { left: number; top: number; s: number } {
  const s = screen.h / REF.h;
  const { x, y } = at(id, places);
  const z = scaleOf(id, places) * s;
  const w = SPOTS[id].w * z;
  const edge = SHADE * s;
  const wanted = screen.w / 2 + (x - REF.w / 2) * s - inset(id, w);
  const left = Math.max(edge, Math.min(wanted, screen.w - edge - w));
  const top = Math.max(edge, Math.min(y * s, screen.h - SPOTS[id].h * z));
  return { left: left + inset(id, w), top, s: z };
}

/** Where the player put it, or its own place. */
export function at(id: SpotId, places: Places): { x: number; y: number } {
  const own = places?.[id]?.at;
  return own ? { x: own[0], y: own[1] } : { x: SPOTS[id].x, y: SPOTS[id].y };
}

/** A screen of this shape, as high as the reference one: a wide one reaches out
 *  on both sides alike. */
export const refScreen = (size: { w: number; h: number }) => ({ w: (REF.h * size.w) / size.h, h: REF.h });

/** Where a piece is after it was dragged so far on a screen of this shape,
 *  px of the reference screen, and stays on it. */
export function dragged(id: SpotId, places: Places, dx: number, dy: number, size = REF): [number, number] {
  const screen = refScreen(size);
  const out = (screen.w - REF.w) / 2;
  const from = spotOf(id, places, screen);
  const at = { ...places?.[id], at: [from.left + dx - out, from.top + dy] as [number, number], size: places?.[id]?.size ?? "normal" };
  const to = spotOf(id, { ...places, [id]: at }, screen);
  return [Math.round(to.left - out), Math.round(to.top)];
}
