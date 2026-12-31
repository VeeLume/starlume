// What the overlay shows at a moment: from the game in the overlay window
// (/hud), and as examples on the Overlay page.

import type { AppSettings, NoAirView, OverlayNavView, OverlayNeedsView, PullUpView, Stops } from "$lib/bindings";
import { EXAMPLE as NAV, EXAMPLE_AHEAD, EXAMPLE_BRAKE, EXAMPLE_DOWN, EXAMPLE_GO, EXAMPLE_PULL } from "$lib/maps/way/plate";
import { EXAMPLE as MINING, type LivePlateData, type RockShown } from "$lib/modules/mining/plates";
import { EXAMPLE as NEEDS } from "./needs";
import { type PieceId, shows } from "./pieces";
import { EXAMPLE as STOPS } from "./stops";

export interface Shown {
  /** Without a rock what it waits for. The charge marks the steps. */
  rock: { wait: string; rock: RockShown | null; charge: number | null } | null;
  laser: LivePlateData | null;
  nav: OverlayNavView | null;
  stops: Stops | null;
  needs: OverlayNeedsView | null;
  air: NoAirView | null;
  pull: PullUpView | null;
}

export const NOTHING: Shown = { rock: null, laser: null, nav: null, stops: null, needs: null, air: null, pull: null };

/** The course has parts that come up only at their moment. */
export type Moment = "way" | "down" | "ahead";
export const MOMENTS: { value: Moment; label: string }[] = [
  { value: "way", label: "On the way" },
  { value: "down", label: "Way down" },
  { value: "ahead", label: "Ground ahead" },
];
const COURSE = { way: NAV, down: EXAMPLE_DOWN, ahead: EXAMPLE_AHEAD };

/** The moment that has a piece in it, with what is up beside it. */
export function example(id: PieceId, s: AppSettings, moment: Moment = "way"): Shown {
  const facts = new Set(s.overlay_mining.rock_facts);
  const needs = needsExample(s);
  switch (id) {
    case "rock":
    case "laser":
      return {
        ...NOTHING,
        rock: { wait: "", rock: MINING.rock(facts), charge: 0.41 },
        laser: MINING.live(s.overlay_mining.live_facts),
      };
    case "air":
      return { ...NOTHING, air: { health: 98 }, needs };
    case "pull":
      return { ...NOTHING, nav: EXAMPLE_PULL, stops: STOPS };
    case "brake":
      return { ...NOTHING, nav: EXAMPLE_BRAKE, stops: STOPS };
    case "down":
      return { ...NOTHING, nav: EXAMPLE_GO, stops: STOPS };
    case "course":
      return { ...NOTHING, nav: COURSE[moment], stops: STOPS, needs };
    default:
      return { ...NOTHING, nav: NAV, stops: STOPS, needs };
  }
}

/** A drink just taken and a reminder, as far as they are on. */
function needsExample(s: AppSettings): OverlayNeedsView | null {
  const all = shows("needs", "keep", s);
  const thirst = shows("needs", "rise", s) || all ? NEEDS.thirst : null;
  const hunger = shows("needs", "soon", s) ? NEEDS.hunger : all && NEEDS.hunger ? { ...NEEDS.hunger, soon: null } : null;
  return thirst || hunger ? { thirst, hunger } : null;
}
