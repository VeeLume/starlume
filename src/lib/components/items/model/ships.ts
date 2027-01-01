// The rows of My Items' Ships page: one for each ship of yours, those you have
// several alike of that nobody can tell apart as one. Pure.

import type { ItemKindView, ShipRowView } from "$lib/bindings";
import { SHIP_KINDS, kindOf } from "$lib/catalog/ships";
import { differencesOf, partsOf, reportedTypes, type Difference, type ShipPart } from "./loadout";
import { AWAY, UNSPAWNED, type Area, type Places, type Spot } from "./places";
import { isBricked, stowed, type ItemNode, type ShipNode, type Tree } from "./tree";

const GROUND = "Ground vehicles";
const SUITS = "Power suits";
/** Mission ships' kinds, with what drives and what one wears. */
export const MY_SHIP_KINDS = [...SHIP_KINDS.filter((k) => k !== "Other"), GROUND, SUITS, "Other"];

export function shipKind(k: ItemKindView, role: string | null): string {
  if (k.sub_type === "Vehicle_PowerSuit") return SUITS;
  return k.sub_type === "Vehicle_GroundVehicle" ? GROUND : kindOf(role).kind;
}

export interface OwnedShip {
  node: ShipNode;
  /** All of them, `node` the first. */
  nodes: ShipNode[];
  kind: string;
  /** The first of its roles: "Light Freight"; "" where the game has none. */
  role: string;
  /** Null for one that was replaced and is nowhere. */
  spot: Spot | null;
  area: Area | null;
  /** The ship it stands in. */
  on: ShipNode | null;
  aboard: ShipNode[];
  parts: ShipPart[];
  /** Parts that are not what it came with. */
  changed: number;
  /** What is not as saved; null when that cannot be said. */
  off: Difference[] | null;
  stored: ItemNode[];
  /** What the search looks in. */
  text: string;
}

const count = (list: { n: number }[]) => list.reduce((n, x) => n + x.n, 0);
export const partCount = (s: OwnedShip) => count(s.parts);
export const offCount = (s: OwnedShip) => count(s.off ?? []);
export const changedParts = (s: OwnedShip) => s.parts.filter((p) => p.changed);

export function shipsOf(tree: Tree, places: Places, catalog: readonly ShipRowView[], bricked = false): OwnedShip[] {
  const roles = new Map(catalog.map((s) => [s.guid.toLowerCase(), s.role]));
  const reported = reportedTypes(tree.ships.map((n) => n.ship));
  const out = new Map<string, OwnedShip>();
  for (const node of tree.ships) {
    const gone = isBricked(node);
    if (gone && !bricked) continue;
    const role = roles.get(node.ship.kind.guid.toLowerCase()) ?? null;
    const kind = shipKind(node.ship.kind, role);
    const at = node.virtual ? (gone ? null : { spot: node.ship.geid ? AWAY : UNSPAWNED, area: null }) : places.of(node);
    const aboard = node.kids.filter((k): k is ShipNode => k.type === "ship");
    const parts = partsOf(node.ship, reported);
    const on = node.parent?.type === "ship" ? node.parent : null;
    const stored = stowed(node, (n) => bricked || !isBricked(n));
    const ship: OwnedShip = {
      node,
      nodes: [node],
      kind,
      role: role?.split(" / ")[0] ?? "",
      spot: at?.spot ?? null,
      area: at?.area ?? null,
      on,
      aboard,
      parts,
      changed: count(parts.filter((p) => p.changed)),
      off: differencesOf(node.ship, reported, new Set(aboard.map((a) => a.ship.kind.guid))),
      stored,
      text: [node.name, kind, role, at?.spot.name, at?.spot.rest, at?.spot.planet, at?.spot.system, on?.name, ...parts.map((p) => p.part.name), ...stored.map((n) => n.name)].filter(Boolean).join(" ").toLowerCase(),
    };
    // Nothing tells two of them apart that stand in no place.
    const key = node.virtual ? [node.ship.kind.guid, ship.spot?.id, node.ship.source, node.ship.rental_expiry, ...changedParts(ship).map((p) => `${p.part.guid}${p.n}`)].join("|") : node.id;
    const same = out.get(key);
    if (same) same.nodes.push(node);
    else out.set(key, ship);
  }
  return [...out.values()];
}
export const shipCount = (list: OwnedShip[]) => list.reduce((n, s) => n + s.nodes.length, 0);

export const OWNED_SHIP_SORTS = [
  { value: "place", label: "Place first" },
  { value: "name", label: "Name" },
  { value: "changed", label: "Most changed" },
];
const byName = (a: OwnedShip, b: OwnedShip) => a.node.name.localeCompare(b.node.name);
const byWork = (a: OwnedShip, b: OwnedShip) => Number(!!b.off?.length) - Number(!!a.off?.length) || b.changed - a.changed || byName(a, b);

export function groupOwnedShips(list: OwnedShip[], sort: string): { label: string; ships: OwnedShip[] }[] {
  if (sort === "name") return list.length ? [{ label: "", ships: [...list].sort(byName) }] : [];
  if (sort === "changed") return list.length ? [{ label: "", ships: [...list].sort((a, b) => b.changed - a.changed || byName(a, b)) }] : [];
  const is = (id: string) => list.filter((s) => s.spot?.id === id);
  return [
    { label: "Place known", ships: list.filter((s) => s.spot && s.area).sort(byWork) },
    { label: AWAY.name, ships: is(AWAY.id).sort(byWork) },
    { label: UNSPAWNED.name, ships: is(UNSPAWNED.id).sort(byName) },
    { label: "Bricked", ships: list.filter((s) => !s.spot).sort(byName) },
  ].filter((g) => g.ships.length);
}
