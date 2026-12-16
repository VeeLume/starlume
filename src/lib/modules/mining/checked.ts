// What the mining overlay's reading is checked against the game with, and
// the Overlay page's note about it (the maintainer's call: the overlay shows
// its values on every ship and screen size, unmarked; the app says what is
// checked, so people can compare). A setup checked anew is one more line in
// CHECKED.

/** A ship (its class, as the game's telemetry names it) at a screen size,
 *  whose reading was scored against the game. */
export type CheckedSetup = { ship: string; name: string; width: number; height: number };

export const CHECKED: CheckedSetup[] = [{ ship: "DRAK_Golem", name: "Golem", width: 2560, height: 1440 }];

/** What the note knows of you now: the telemetry opt-in is off, you sit in
 *  no vehicle (or the stream isn't served), or the vehicle's class. */
export type Seat = { kind: "unknown" } | { kind: "none" } | { kind: "ship"; ship: string };

function listed(items: string[]): string {
  if (items.length < 2) return items[0] ?? "";
  return `${items.slice(0, -1).join(", ")} and ${items.at(-1)}`;
}

/** The note's lines, each a sentence or two of its own. */
export function checkedNote(seat: Seat, checked: CheckedSetup[] = CHECKED): string[] {
  const setups = listed(checked.map((c) => `a ${c.name} at ${c.width}x${c.height}`));
  const now = {
    unknown: "Which ship you sit in is known only with the game's telemetry on.",
    none: "You sit in no ship right now.",
    ship: checked.some((c) => seat.kind === "ship" && c.ship === seat.ship)
      ? "The ship you sit in now is a checked one."
      : "The ship you sit in now is not checked.",
  }[seat.kind];
  return [
    `The values are checked against the game on ${setups}.`,
    "Other ships and screen sizes are read too, but not checked. Compare the plates with the game's scan panel.",
    "The ROC still uses an older reader that misreads more often. Small screens such as 1280x720 read poorly.",
    now,
  ];
}
