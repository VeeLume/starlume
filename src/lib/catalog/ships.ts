// Mission ships' model: each ship with the parts and missions the view's
// shared tables give it, the kind it is of, and what narrows the list. Pure.
// The game has several loadouts of one ship; a part says how many of them
// carry it.

import type { CatalogMissionView, CatalogShipsView } from "$lib/bindings";
import { realName, textParts } from "$lib/missions";
import { fmtN, shelfNames, shelfOf, type Shelf } from "./model";

// ── What a ship is ──────────────────────────────────────────────────────────

/** The kinds of the left column, each with the roles it is made of. Starlume's
 *  own: the game only has the forty roles ("Light Freight / Medium Fighter"),
 *  of which the first decides. */
const KIND_ROLES: [string, RegExp][] = [
  ["Fighters", /Fighter|Interceptor|Interdiction/],
  ["Gunships and bombers", /Gun ?ship|Bomber|Dropship/],
  ["Warships", /Corvette|Frigate|Destroyer/],
  ["Freight", /Freight/],
  ["Exploration", /Pathfinder|Expedition/],
  ["Starters", /Starter/],
  ["Industry", /Mining|Salvage|Refuel/],
  ["Racing and touring", /Racing|Touring/],
  ["Other", /./],
];
export const SHIP_KINDS = KIND_ROLES.map(([kind]) => kind);
const PART_ORDER = ["Light", "Medium", "Heavy", "Stealth", "Gunships", "Bombers", "Dropships"];

/** A ship's kind, and its part of that kind. */
export function kindOf(role: string | null): { kind: string; part: string } {
  const [first, second] = (role ?? "").split(" / ");
  const kind = KIND_ROLES.find(([, roles]) => roles.test(first))?.[0] ?? "Other";
  const words = first.split(" ");
  const last = words[words.length - 1] || "Other";
  switch (kind) {
    case "Fighters":
      return { kind, part: /^(Light|Medium|Heavy|Stealth) Fighter$/.test(first) ? words[0] : "Other" };
    case "Freight":
      return { kind, part: words.length > 1 ? words[0] : "Other" };
    case "Gunships and bombers":
      return { kind, part: /Bomber/.test(first) ? "Bombers" : /Dropship/.test(first) ? "Dropships" : "Gunships" };
    case "Warships":
      return { kind, part: `${last}s` };
    case "Starters":
      return { kind, part: second ?? "Other" };
    default:
      return { kind, part: last };
  }
}

/** A kind's parts: by size where they have one, else the most ships first. */
export function shipParts(ships: Ship[]): string[] {
  const n = new Map<string, number>();
  for (const s of ships) n.set(s.part, (n.get(s.part) ?? 0) + 1);
  const at = (p: string) => (PART_ORDER.includes(p) ? PART_ORDER.indexOf(p) : p === "Other" ? 99 : 50);
  return [...n.keys()].sort((a, b) => at(a) - at(b) || n.get(b)! - n.get(a)! || a.localeCompare(b));
}
/** Over its ships in the list: "Light fighters". */
export const partHeading = (kind: string, part: string) =>
  PART_ORDER.slice(0, 4).includes(part) && (kind === "Fighters" || kind === "Freight") ? `${part} ${kind.toLowerCase()}` : part;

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

/** The missions of one faction that can bring a ship. */
export interface ShipFaction {
  /** What the address names it by. */
  key: string;
  name: string;
  count: number;
  /** Their names with how many share one; a few have none. */
  titles: [title: string, n: number][];
  unnamed: number;
}
export const NO_FACTION = "none";

export interface Ship {
  name: string;
  role: string | null;
  kind: string;
  part: string;
  loadouts: number;
  /** The ones no shop sells first, the rarest leading; then by price. */
  parts: ShipPart[];
  /** The parts no shop sells; empty while no prices were ever read. */
  unsold: ShipPart[];
  missions: number;
  /** Whose they are, the most first; those of no faction last. */
  factions: ShipFaction[];
  /** Everything the search looks at, spaced and lowercase. */
  text: string;
}

/** A mission's name as the game shows it; null when there is nothing but what
 *  the game fills in. */
function nameOf(title: string): string | null {
  const parts = textParts(realName(title) ?? "");
  return parts.every((p) => p.slot) ? null : parts.map((p) => p.text).join("").trim();
}

function factionsOf(missions: CatalogMissionView[]): ShipFaction[] {
  const by = Map.groupBy(missions, (m) => m.faction ?? NO_FACTION);
  return [...by]
    .map(([key, list]): ShipFaction => {
      const titles = new Map<string, number>();
      for (const m of list) {
        const name = nameOf(m.title);
        if (name) titles.set(name, (titles.get(name) ?? 0) + 1);
      }
      const named = [...titles].sort(([a], [b]) => a.localeCompare(b));
      return { key, name: key === NO_FACTION ? "No faction" : key, count: list.length, titles: named, unnamed: list.length - named.reduce((n, [, k]) => n + k, 0) };
    })
    .sort(byCount);
}
const byCount = (a: { key: string; name: string; count: number }, b: { key: string; name: string; count: number }) =>
  Number(a.key === NO_FACTION) - Number(b.key === NO_FACTION) || b.count - a.count || a.name.localeCompare(b.name);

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
    const missions = s.missions.map((m) => view.missions[m]);
    const words = [s.name, s.role, ...parts.flatMap((p) => [p.name, p.stat, p.shelf.one]), ...missions.flatMap((m) => [nameOf(m.title), m.faction])];
    return {
      name: s.name,
      role: s.role,
      ...kindOf(s.role),
      loadouts: s.loadouts,
      parts,
      unsold: priced ? parts.filter((p) => p.price == null) : [],
      missions: missions.length,
      factions: factionsOf(missions),
      text: ` ${words.filter(Boolean).join(" ").toLowerCase()} `,
    };
  });
  return ships.sort((a, b) => b.unsold.length - a.unsold.length || b.missions - a.missions || a.name.localeCompare(b.name));
}

/** The ships whose name, part or mission has the phrase. A whole phrase, not
 *  loose words: over a ship's hundred missions those match nearly anything. */
export function findShips(ships: Ship[], q: string): Ship[] {
  const phrase = q.trim().toLowerCase().replace(/\s+/g, " ");
  return phrase ? ships.filter((s) => s.text.includes(phrase)) : ships;
}

// ── What narrows the list ───────────────────────────────────────────────────

export interface ShipFilter {
  /** "" for all, as the rest. */
  kind: string;
  /** A part's GUID. */
  carries: string;
  /** A faction's key. */
  faction: string;
  /** Only ships with a part no shop sells. */
  rare: string;
}
/** The ships the filter leaves. `but` leaves one of its narrowings out, for
 *  the counts beside that one's choices. */
export const narrowShips = (ships: Ship[], f: ShipFilter, but?: keyof ShipFilter): Ship[] =>
  ships.filter(
    (s) =>
      (but === "kind" || !f.kind || s.kind === f.kind) &&
      (but === "carries" || !f.carries || s.parts.some((p) => p.guid === f.carries)) &&
      (but === "faction" || !f.faction || s.factions.some((x) => x.key === f.faction)) &&
      (but === "rare" || !f.rare || s.unsold.length > 0),
  );

/** What a ship is looked for: the parts no shop sells, or any while no prices
 *  were read. */
export const wantedOf = (s: Ship, priced: boolean) => (priced ? s.unsold : s.parts);

/** The parts on these ships by kind, those on the most ships first. */
export function partGroups(ships: Ship[], priced: boolean): { name: string; parts: { part: ShipPart; count: number }[] }[] {
  const on = new Map<string, { part: ShipPart; count: number }>();
  for (const s of ships)
    for (const part of wantedOf(s, priced)) {
      const had = on.get(part.guid);
      if (had) had.count++;
      else on.set(part.guid, { part, count: 1 });
    }
  const shelves = Map.groupBy(on.values(), (o) => o.part.shelf.name);
  return [...shelfNames(), "Other"]
    .filter((name) => shelves.has(name))
    .map((name) => ({ name, parts: shelves.get(name)!.sort((a, b) => b.count - a.count || a.part.name.localeCompare(b.part.name)) }));
}

/** The factions whose missions bring these ships, with how many. */
export function shipFactions(ships: Ship[]): { key: string; name: string; count: number }[] {
  const on = new Map<string, { key: string; name: string; count: number }>();
  for (const s of ships)
    for (const { key, name } of s.factions) {
      const had = on.get(key);
      if (had) had.count++;
      else on.set(key, { key, name, count: 1 });
    }
  return [...on.values()].sort(byCount);
}

/** How many of these parts a row has room for, in px at the usual text size:
 *  the first always, three at most. Narrower text only leaves a gap. */
export function partsThatFit(names: string[], room: number): number {
  let used = 0;
  let n = 0;
  for (const name of names.slice(0, 3)) {
    used += name.length * 6.3 + 39;
    if (n && used > room - 26) break;
    n++;
  }
  return n;
}

export const SHIP_SORTS = [
  { value: "parts", label: "Most not in shops" },
  { value: "missions", label: "Most missions" },
  { value: "name", label: "Name" },
];
export interface ShipGroup {
  label: string;
  ships: Ship[];
}
/** The list under its headings: a kind by its parts, else what is worth a look
 *  before the rest. `ships` stand with the most parts no shop sells first. */
export function groupShips(ships: Ship[], sort: string, f: ShipFilter, priced: boolean): ShipGroup[] {
  if (sort !== "parts") {
    const by = sort === "name" ? (a: Ship, b: Ship) => a.name.localeCompare(b.name) : (a: Ship, b: Ship) => missionsOf(b, f.faction) - missionsOf(a, f.faction) || a.name.localeCompare(b.name);
    return some([{ label: "Ships", ships: [...ships].sort(by) }]);
  }
  if (f.kind) return shipParts(ships).map((part) => ({ label: partHeading(f.kind, part), ships: ships.filter((s) => s.part === part) }));
  if (f.carries || !priced) return some([{ label: "Ships", ships }]);
  return some([
    { label: "With parts no shop sells", ships: ships.filter((s) => s.unsold.length) },
    { label: "Everything on them is in shops", ships: ships.filter((s) => !s.unsold.length) },
  ]);
}
const some = (groups: ShipGroup[]) => groups.filter((g) => g.ships.length);

/** How many missions bring it, of one faction when that is asked. */
export const missionsOf = (s: Ship, faction: string) => (faction ? (s.factions.find((f) => f.key === faction)?.count ?? 0) : s.missions);

/** "in 3 of 32 loadouts"; nothing for a ship with one. */
export const inLoadouts = (carrying: number, loadouts: number) => (loadouts > 1 ? `in ${fmtN(carrying)} of ${fmtN(loadouts)} loadouts` : "");
