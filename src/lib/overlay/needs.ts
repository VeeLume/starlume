// The overlay's thirst and hunger chips as data. The overlay window
// (NeedsHud) and the Overlay page's preview (NeedsPreview) draw the same
// chips from it.

import type { NeedView, OverlayNeedsView } from "$lib/bindings";

/** The chips' spot on a 2560x1440 screen: right below the game's own status
 *  cards, which end at 1375, and as wide as one of them. overlay.rs keeps the
 *  same area clear (LAYER_AREAS). */
export const REF = { w: 2560, h: 1440 };
export const SPOT = { x: 57, y: 1386 };

/** What brings a chip up; a player can switch each off. */
export const NEEDS_PARTS = [
  { id: "rise", label: "While you eat or drink" },
  { id: "soon", label: "30 and 10 minutes before red" },
] as const;

/** The game's own icon is yellow below this, and red. */
const LOW = 40;
const RED = 25;

export interface NeedShown {
  id: "thirst" | "hunger";
  label: string;
  /** How full; as a reminder, the minutes until it turns red. */
  figure: string;
  tone: "calm" | "low" | "red";
  /** The bar, percent: what was there before, and what came on top. */
  was: number;
  came: number;
}

const shown = (id: NeedShown["id"], label: string, n: NeedView): NeedShown => ({
  id,
  label,
  figure: n.soon === null ? `${n.level} %` : `${n.soon} min`,
  tone: n.level < RED ? "red" : n.level < LOW ? "low" : "calm",
  was: Math.max(0, n.level - (n.gain ?? 0)),
  came: Math.min(n.gain ?? 0, n.level),
});

/** The chips that are up, in the order of the game's cards. */
export const needsOf = (view: OverlayNeedsView): NeedShown[] => [
  ...(view.thirst ? [shown("thirst", "Thirst", view.thirst)] : []),
  ...(view.hunger ? [shown("hunger", "Hunger", view.hunger)] : []),
];

/** What the Overlay page's preview shows: a drink just taken, and a reminder. */
export const EXAMPLE: OverlayNeedsView = {
  thirst: { level: 69, gain: 38, soon: null },
  hunger: { level: 38, gain: null, soon: 30 },
};
