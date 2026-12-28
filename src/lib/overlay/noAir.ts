// Where the "No air" sign sits, shared by the overlay window (NoAirHud) and
// the Overlay page's preview (NoAirPreview).

import type { NoAirView } from "$lib/bindings";

/** On a 2560x1440 screen: above the middle, clear of the crosshair and of a
 *  cockpit's own warnings below it. overlay.rs keeps the same area clear
 *  (LAYER_AREAS). */
export const REF = { w: 2560, h: 1440 };
export const SPOT = { x: 1110, y: 240, w: 340 };

/** What the preview shows. */
export const EXAMPLE: NoAirView = { health: 98 };
