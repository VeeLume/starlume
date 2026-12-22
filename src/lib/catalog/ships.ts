// The Mission ships tab's model: each ship with the parts and missions the
// view's shared tables give it, and what the search finds. Pure. The game
// has several loadouts of one ship; a part says how many of them carry it.

import type { CatalogMissionView, CatalogShipsView } from "$lib/bindings";
import { fmtN, shelfOf, type Shelf } from "./model";

export interface ShipPart {
  /** What `/catalog?sel=` opens. */
  guid: string;
  name: string;
  shelf: Shelf;
  stat: string | null;
  /** The cheapest shop's price; null: no shop sells it. */
  price: number | null;
  /** How many of the ship's loadouts carry it. */
  carrying: number;
}

export interface Ship {
  name: string;
  role: string | null;
  loadouts: number;
  /** The ones no shop sells first, the rarest leading; then by price. */
  parts: ShipPart[];
  /** The parts no shop sells; empty while no prices were ever read. */
  unsold: ShipPart[];
  missions: CatalogMissionView[];
  /** Everything the search looks at, spaced and lowercase. */
  text: string;
}

/** The ships, the most parts no shop sells first. */
export function shipsOf(view: CatalogShipsView): Ship[] {
  const priced = view.pricesAt != null;
  /** How many ships carry each part: few make it rare. */
  const on = view.parts.map(() => 0);
  for (const s of view.ships) for (const p of s.parts) on[p.part]++;

  const ships = view.ships.map((s): Ship => {
    const parts = s.parts
      .map((p) => ({ ...p, view: view.parts[p.part] }))
      .sort((a, b) => {
        const [x, y] = [a.view, b.view];
        if (x.price == null && y.price == null) return on[a.part] - on[b.part] || x.name.localeCompare(y.name);
        return x.price == null ? -1 : y.price == null ? 1 : y.price - x.price || x.name.localeCompare(y.name);
      })
      .map(({ view: p, carrying }): ShipPart => ({ guid: p.guid, name: p.name, shelf: shelfOf(p.itemType), stat: p.stat, price: p.price, carrying }));
    const missions = s.missions
      .map((m) => view.missions[m])
      .sort((a, b) => a.title.localeCompare(b.title) || (a.faction ?? "").localeCompare(b.faction ?? ""));
    const words = [s.name, s.role, ...parts.flatMap((p) => [p.name, p.stat, p.shelf.one]), ...missions.flatMap((m) => [m.title, m.faction])];
    return {
      name: s.name,
      role: s.role,
      loadouts: s.loadouts,
      parts,
      unsold: priced ? parts.filter((p) => p.price == null) : [],
      missions,
      text: ` ${words.filter(Boolean).join(" ").toLowerCase()} `,
    };
  });
  return ships.sort((a, b) => b.unsold.length - a.unsold.length || b.missions.length - a.missions.length || a.name.localeCompare(b.name));
}

/** The ships whose name, part or mission has the phrase. A whole phrase, not
 *  loose words: over a ship's hundred missions those match nearly anything. */
export function findShips(ships: Ship[], q: string): Ship[] {
  const phrase = q.trim().toLowerCase().replace(/\s+/g, " ");
  return phrase ? ships.filter((s) => s.text.includes(phrase)) : ships;
}

/** "in 3 of 32 loadouts"; nothing for a ship with one. */
export const inLoadouts = (carrying: number, loadouts: number) => (loadouts > 1 ? `in ${fmtN(carrying)} of ${fmtN(loadouts)} loadouts` : "");

/** "S2 power plant, in 3 of 32 loadouts". */
export function partText(p: ShipPart, loadouts: number): string {
  const kind = [p.stat, p.shelf.one.toLowerCase()].filter(Boolean).join(" ");
  return [kind, inLoadouts(p.carrying, loadouts)].filter(Boolean).join(", ");
}
