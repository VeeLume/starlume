// What is on a ship: its parts, which of them you changed, and what is not as
// its saved loadout says. Pure.
//
// The stash is no full record of a ship: it never holds some kinds of part
// (flight blades, mining modules, doors), swapped parts stand at other ports
// than saved, and a docked ship's parts are its own. So the ship is compared as
// a whole, by part and number, and only in the kinds the stash does report.

import type { ItemKindView, LoadoutSlotView, ShipView } from "$lib/bindings";

const SECTIONS = {
  Weapons: "Weapon",
  Missiles: "Missile",
  Mining: "Mining",
  Utility: "Utility",
  Shields: "Shield",
  "Power plants": "Power plant",
  Coolers: "Cooler",
  Quantum: "Quantum drive",
  Radar: "Radar",
  "Life support": "Life support",
  Mounts: "Mount",
  Modules: "Module",
  Flight: "Flight blade",
  Cargo: "Cargo",
  Paint: "Paint",
  Other: "",
} as const;
export type Section = keyof typeof SECTIONS;
const ORDER = Object.keys(SECTIONS) as Section[];

const SECTION: Record<string, Section> = {
  WeaponGun: "Weapons",
  Missile: "Missiles",
  MissileLauncher: "Missiles",
  GroundVehicleMissileLauncher: "Missiles",
  WeaponMining: "Mining",
  MiningModifier: "Mining",
  SalvageHead: "Mining",
  SalvageModifier: "Mining",
  TractorBeam: "Utility",
  Shield: "Shields",
  PowerPlant: "Power plants",
  Cooler: "Coolers",
  QuantumDrive: "Quantum",
  JumpDrive: "Quantum",
  Radar: "Radar",
  LifeSupportGenerator: "Life support",
  Turret: "Mounts",
  ToolArm: "Mounts",
  UtilityTurret: "Mounts",
  Module: "Modules",
  FlightController: "Flight",
  Container: "Cargo",
  Cargo: "Cargo",
  InventoryContainer: "Cargo",
  Paints: "Paint",
};
const sectionOf = (k: ItemKindView): Section => SECTION[k.item_type] ?? "Other";
/** What one of them is: "Shield", "Missile rack". */
export function partWord(k: ItemKindView): string {
  if (/MissileLauncher$/.test(k.item_type)) return "Missile rack";
  if (k.item_type === "JumpDrive") return "Jump drive";
  return SECTIONS[sectionOf(k)];
}

/** A ship's plumbing, never a choice. */
const PLUMBING = new Set(["Usable", "ControlPanel", "Relay", "SeatAccess", "SeatDashboard", "Door", "DoorController", "WheeledController"]);
const isPart = (k: ItemKindView) => !PLUMBING.has(k.item_type) && k.name !== "Fuse" && !isShip(k);
const isShip = (k: ItemKindView) => k.item_type.startsWith("NOITEM");

interface PortRow {
  path: string[];
  stock: ItemKindView | null;
  /** What a claim restores: the saved loadout, else stock. */
  saved: ItemKindView | null;
  fitted: ItemKindView | null;
}

/** One row per port of the loadouts, joined with what is fitted there now;
 *  `null` when the ship has none (not fetched). */
function portRows(ship: ShipView): PortRow[] | null {
  if (!ship.saved && !ship.stock) return null;
  const toMap = (slots: LoadoutSlotView[] | null) => new Map((slots ?? []).map((s) => [s.path.join("/"), s]));
  const stock = toMap(ship.stock);
  // No saved loadout recorded: a claim delivers stock.
  const saved = ship.saved ? toMap(ship.saved) : stock;
  const fitted = ship.fitted.map((f) => ({ f, used: false }));
  return [...new Set([...saved.keys(), ...stock.keys()])].map((p) => {
    const path = (saved.get(p) ?? stock.get(p))!.path;
    const [was, want] = [stock.get(p)?.item ?? null, saved.get(p)?.item ?? null];
    const here = fitted.filter((x) => !x.used && x.f.port === path.at(-1));
    const hit = here.find((x) => x.f.kind.guid === (want ?? was)?.guid) ?? here[0];
    if (hit) hit.used = true;
    return { path, stock: was, saved: want, fitted: hit?.f.kind ?? null };
  });
}
/** Ports where the loadout has a ship: what is under them is that ship's. */
const docks = (rows: PortRow[]) => new Map(rows.flatMap((r) => (r.saved && isShip(r.saved) ? [[r.path[0], r.saved] as const] : [])));

export interface ShipPart {
  part: ItemKindView;
  section: Section;
  n: number;
  /** Not what it came with. */
  changed: boolean;
  /** What it came with there; null for nothing. */
  instead: ItemKindView | null;
}

/** The parts on a ship, as fitted or, where that cannot be read, as saved. */
export function partsOf(ship: ShipView, reported: ReadonlySet<string>): ShipPart[] {
  const rows = portRows(ship);
  const out = new Map<string, ShipPart>();
  const add = (part: ItemKindView, stock: ItemKindView | null, compared: boolean) => {
    if (!isPart(part)) return;
    const changed = compared && part.guid !== stock?.guid;
    const key = `${part.guid}|${changed ? (stock?.guid ?? "-") : ""}`;
    const e = out.get(key);
    if (e) e.n++;
    else out.set(key, { part, section: sectionOf(part), n: 1, changed, instead: changed ? stock : null });
  };
  if (!rows) for (const f of ship.fitted) add(f.kind, null, false);
  else {
    const docked = docks(rows);
    const read = ship.fitted.length > 0;
    for (const r of rows) {
      if (docked.has(r.path[0])) continue;
      const unread = !read || (r.saved && !reported.has(r.saved.item_type));
      const part = r.fitted ?? (unread ? r.saved : null);
      if (part) add(part, r.stock, true);
    }
  }
  return [...out.values()].sort((a, b) => ORDER.indexOf(a.section) - ORDER.indexOf(b.section) || (b.part.size ?? 0) - (a.part.size ?? 0) || a.part.name.localeCompare(b.part.name));
}

/** The kinds of part the stash holds on any of your ships. */
export const reportedTypes = (ships: ShipView[]): ReadonlySet<string> => new Set(ships.flatMap((s) => s.fitted.map((f) => f.kind.item_type)));

export interface Difference {
  /** In the saved loadout and not on the ship. What is on it beyond the saved
   *  ones is no difference: a saved loadout does not name every part. */
  saved: ItemKindView;
  /** On the ship in its place. */
  fitted: ItemKindView | null;
  n: number;
  /** It is a ship that is not aboard. */
  ship: boolean;
}

/** What is not as saved; `null` when that cannot be said (nothing read of what
 *  is on it, or no loadout). `aboard`: the ships in it, by what they are. */
export function differencesOf(ship: ShipView, reported: ReadonlySet<string>, aboard: ReadonlySet<string> = new Set()): Difference[] | null {
  const rows = ship.geid && ship.place && ship.fitted.length ? portRows(ship) : null;
  if (!rows) return null;
  const docked = docks(rows);
  const counts = (k: ItemKindView | null): k is ItemKindView => !!k && isPart(k) && reported.has(k.item_type);
  const missing: ItemKindView[] = [];
  const extra: ItemKindView[] = [];
  for (const r of rows) {
    if (docked.has(r.path[0]) || r.fitted?.guid === r.saved?.guid) continue;
    // Missiles are spent, not taken off.
    if (r.saved?.item_type === "Missile" && !r.fitted) continue;
    if (counts(r.saved)) missing.push(r.saved);
    if (counts(r.fitted)) extra.push(r.fitted);
  }
  // At another port than saved is still on the ship.
  for (const k of [...missing]) {
    const i = extra.findIndex((e) => e.guid === k.guid);
    if (i < 0) continue;
    extra.splice(i, 1);
    missing.splice(missing.indexOf(k), 1);
  }
  const out = new Map<string, Difference>();
  const add = (saved: ItemKindView, fitted: ItemKindView | null, ship = false) => {
    const key = `${saved.guid}|${fitted?.guid}`;
    const e = out.get(key);
    if (e) e.n++;
    else out.set(key, { saved, fitted, n: 1, ship });
  };
  for (const k of missing) {
    const i = extra.findIndex((e) => e.item_type === k.item_type);
    add(k, i < 0 ? null : extra.splice(i, 1)[0]);
  }
  const within = new Set([...aboard, ...ship.fitted.map((f) => f.kind.guid)]);
  for (const k of docked.values()) if (!within.has(k.guid)) add(k, null, true);
  return [...out.values()];
}
