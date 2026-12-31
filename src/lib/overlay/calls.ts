// The one warning over the game at a time, in one place for all: what to do,
// in a word, how, and the figure it is about. What each is told from:
// pull_up.rs and the way to the target (overlay_nav.rs), no_air.rs.

import type { AppSettings, NoAirView, OverlayNavView, PullUpView } from "$lib/bindings";
import { downOf, groundIn } from "$lib/maps/way/plate";
import { far } from "$lib/maps/star/flight";

export type CallId = "pull" | "air" | "brake" | "down";

export interface CallShown {
  id: CallId;
  word: string;
  /** How. */
  say: string;
  figure: string | null;
  unit: string;
  tone: "red" | "amber" | "accent";
}

/** Ground sooner than this ahead is a warning, s. Further off the course's
 *  picture of it says enough. */
const AHEAD = 15;

/** The flight warnings that are on. Until the player picks they go with the
 *  course and what was left off it, as in AppSettings::flight_warning. */
export function flightWarnings(s: Pick<AppSettings, "overlay_layers" | "overlay_warnings" | "overlay_nav">): CallId[] {
  const own = s.overlay_warnings;
  const ids: [CallId, string][] = [
    ["pull", "ground"],
    ["brake", "brake"],
    ["down", "approach"],
  ];
  const on = (id: CallId, part: string) => (own ? own.includes(id) : !!s.overlay_layers?.includes("nav") && !s.overlay_nav.hidden?.includes(part));
  return ids.filter(([id, part]) => on(id, part)).map(([id]) => id);
}

/** Ground that is hit very soon on the way to the target, m. */
function soon(nav: OverlayNavView): number | null {
  const hits = groundIn(nav);
  const { distance = 0, arrival = null } = nav.way ?? {};
  return hits !== null && arrival && hits / (distance / arrival) < AHEAD ? hits : null;
}

/** What to warn of now: what kills first comes first. */
export function callOf(
  { nav, air, pull }: { nav: OverlayNavView | null; air: NoAirView | null; pull: PullUpView | null },
  on: CallId[],
  health = true,
): CallShown | null {
  const ground = nav && on.includes("pull") ? soon(nav) : null;
  if (on.includes("pull") && (pull || ground !== null))
    return {
      id: "pull",
      word: "Pull up",
      say: pull?.combat ? "Leave nav mode first" : "Ground ahead",
      figure: ground === null ? null : far(ground),
      unit: "",
      tone: "red",
    };
  if (on.includes("air") && air)
    return { id: "air", word: "No air", say: "Helmet on", figure: health ? `${air.health}%` : null, unit: "health", tone: "red" };
  if (on.includes("brake") && nav?.way && nav.stop?.brake === "now")
    return { id: "brake", word: "Brake", say: "Nose first", figure: far(nav.stop.way), unit: "to stop", tone: "amber" };
  const down = on.includes("down") && nav?.way ? downOf(nav.approach) : null;
  if (down?.go && nav?.way) return { id: "down", word: "Go down", say: `Fly ${down.angle}`, figure: far(nav.way.distance), unit: "to go", tone: "accent" };
  return null;
}
