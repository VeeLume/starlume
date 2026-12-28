// The overlay's thirst and hunger strip as data: what it shows of each. The
// overlay window (NeedsHud) and the Overlay page's preview (NeedsPreview)
// draw the same strip from it.

import type { NeedView, OverlayNeedsView } from "$lib/bindings";

/** The strip's spot on a 2560x1440 screen: right below the game's own status
 *  cards, which end at 1375. overlay.rs keeps the same area clear (LAYER_AREAS). */
export const REF = { w: 2560, h: 1440 };
export const SPOT = { x: 46, y: 1382 };

/** What brings the strip up; a player can switch each off. */
export const NEEDS_PARTS = [
  { id: "rise", label: "After eating or drinking" },
  { id: "soon", label: "30 and 10 minutes before red" },
] as const;

/** The game's own icon is yellow below this, and red. */
const LOW = 40;
const RED = 25;

export interface NeedShown {
  id: "thirst" | "hunger";
  label: string;
  level: string;
  gain: string | null;
  /** How long it lasts: until red, or until empty once it is red. */
  until: "Red in" | "Empty in";
  lasts: string;
  holds: boolean;
  tone: "calm" | "low" | "red";
  /** The bar, percent: what was there before, and what came on top. */
  was: number;
  came: number;
}

/** Hours and minutes. */
export function lasting(minutes: number): string {
  if (minutes < 1) return "< 1 min";
  const [h, m] = [Math.floor(minutes / 60), minutes % 60];
  return h ? `${h} h ${String(m).padStart(2, "0")}` : `${m} min`;
}

const shown = (id: NeedShown["id"], label: string, n: NeedView): NeedShown => ({
  id,
  label,
  level: `${n.level} %`,
  gain: n.gain ? `+${n.gain}` : null,
  until: n.level < RED ? "Empty in" : "Red in",
  lasts: lasting(n.lasts),
  holds: n.holds,
  tone: n.level < RED ? "red" : n.level < LOW ? "low" : "calm",
  was: Math.max(0, n.level - (n.gain ?? 0)),
  came: Math.min(n.gain ?? 0, n.level),
});

/** Both, in the order of the game's cards. */
export const needsOf = (view: OverlayNeedsView): NeedShown[] => [shown("thirst", "Thirst", view.thirst), shown("hunger", "Hunger", view.hunger)];

/** What the Overlay page's preview shows: a drink just taken. */
export const EXAMPLE: OverlayNeedsView = {
  thirst: { level: 69, gain: 38, lasts: 65, holds: false },
  hunger: { level: 47, gain: null, lasts: 50, holds: false },
};
