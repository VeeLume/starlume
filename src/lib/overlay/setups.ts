// Where the overlay's pieces stand, per ship: one setup for every ship and on
// foot, and what a ship has of its own. Pure functions over AppSettings: a
// change is the patch to apply.

import type { AppSettings, OverlayPicture, OverlayPlace, ShipRowView } from "$lib/bindings";
import type { Places, SpotId } from "./spots";

/** A ship by its class (`DRAK_Golem`); null: every ship without its own. */
export type SetupId = string | null;
type Kept = Pick<AppSettings, "overlay_places" | "overlay_ships">;

const own = (s: Kept, ship: SetupId): Places => (ship === null ? s.overlay_places : (s.overlay_ships[ship] ?? {}));

/** The places that hold in a ship (settings.rs has the same: `places_in`). */
export const placesIn = (s: Kept, ship: SetupId): Places => (ship === null ? s.overlay_places : { ...s.overlay_places, ...own(s, ship) });

/** Whether a piece has a place or a size of this setup's own. */
export const isOwn = (s: Kept, ship: SetupId, id: SpotId): boolean => !!own(s, ship)[id];

/** Put a piece somewhere or change its size; null: as in every ship, and for
 *  those its own first place. */
export function put(s: Kept, ship: SetupId, id: SpotId, place: OverlayPlace | null): Partial<Kept> {
  const { [id]: _, ...rest } = own(s, ship);
  // In a ship also the first place is one of its own: every ship's may differ.
  const plain = !place || (ship === null && !place.at && place.size === "normal");
  const places = plain ? rest : { ...rest, [id]: place };
  if (ship === null) return { overlay_places: places };
  const { [ship]: __, ...ships } = s.overlay_ships;
  return { overlay_ships: Object.keys(places).length ? { ...ships, [ship]: places } : ships };
}

/** The picture a setup is arranged on: its own, or that of every ship; null:
 *  the example. */
export const pictureOf = (pictures: OverlayPicture[], ship: SetupId): OverlayPicture | null =>
  pictures.find((p) => p.ship === ship) ?? pictures.find((p) => p.ship === null) ?? null;

/** The ships with something of their own. */
export const ownSetups = (s: Kept, pictures: OverlayPicture[]): string[] => [
  ...new Set([...Object.keys(s.overlay_ships), ...pictures.flatMap((p) => p.ship ?? [])]),
];

/** A ship's name; without the game's data its class, readable. */
export const shipName = (ship: string, ships: ShipRowView[] | null): string =>
  ships?.find((s) => s.recordName === ship)?.name ?? ship.replaceAll("_", " ");

export interface SetupOption {
  value: string;
  label: string;
  group?: string;
}
/** What can be picked: every ship first, the one the player sits in, those
 *  with a setup of their own, and the rest. */
export function setupOptions(ships: ShipRowView[] | null, seat: string | null, withOwn: string[], picked: SetupId): SetupOption[] {
  const byName = (list: string[], group: string): SetupOption[] =>
    list.map((value) => ({ value, label: shipName(value, ships), group })).sort((a, b) => a.label.localeCompare(b.label));
  const theirs = withOwn.filter((c) => c !== seat);
  const above = new Set([seat, ...theirs]);
  const rest = new Set([...(ships ?? []).map((s) => s.recordName), ...(picked ? [picked] : [])]);
  return [
    { value: "", label: "Every ship" },
    ...(seat ? byName([seat], "You sit in") : []),
    ...byName(theirs, "With their own"),
    ...byName([...rest].filter((c) => !above.has(c)), "All ships"),
  ];
}
