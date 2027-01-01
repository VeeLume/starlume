// The list of all ships: what narrows it, its order and its groups. Pure.

import type { ShipMarketView, ShipRowView, ShipsHomeView } from "$lib/bindings";
import { SHIP_KINDS, kindOf } from "$lib/catalog/ships";
import { holds } from "$lib/search/match";
import { byGroup, groupOf } from "../group";
import { CLASSES, type Fleet } from "./fleet";

const GROUND = "Ground vehicles";
/** Mission ships' kinds, with what drives. */
export const LIST_KINDS = [...SHIP_KINDS.filter((k) => k !== "Other"), GROUND, "Other"];
export const shipKind = (s: ShipRowView): string => (s.ground ? GROUND : kindOf(s.role).kind);

/** The list beside the kinds: what came with a patch, what was open lately. */
export const NEW = "new";
export const RECENT = "recent";

/** "5.0.0-live.13468618" as a player says it: "5.0", "5.0.1". */
const patchOf = (build: string) => build.split("-")[0].replace(/^(\d+\.\d+)\.0$/, "$1");

/** Without its maker, which the line under it says. */
export function bareName(s: ShipRowView): string {
  const maker = s.manufacturer?.split(" ")[0];
  return maker && s.name.startsWith(`${maker} `) ? s.name.slice(maker.length + 1) : s.name;
}

export interface ListShip {
  ship: ShipRowView;
  kind: string;
  market: ShipMarketView | null;
  /** How many are yours, and how many of them rented. */
  owned: number;
  rented: number;
  /** The patch it came with, "5.0"; "" for one that was there before. */
  since: string;
}

export function listShips(ships: readonly ShipRowView[], home: ShipsHomeView | null, market: (guid: string) => ShipMarketView | null): ListShip[] {
  const owned = new Map(home?.owned?.map((o) => [o.ship, o]));
  const since = new Map(home?.arrivals.map((a) => [a.ship, a.since]));
  return ships.map((ship) => ({
    ship,
    kind: shipKind(ship),
    market: market(ship.guid),
    owned: owned.get(ship.guid)?.count ?? 0,
    rented: owned.get(ship.guid)?.rented ?? 0,
    since: patchOf(since.get(ship.guid) ?? ""),
  }));
}

/** Shops in game sell or rent it; null while no price was ever read. */
const inGame = (s: ListShip) => (s.market ? s.market.buyShops + s.market.rentShops > 0 : null);
export const GET: { value: string; label: string; is: (s: ListShip) => boolean }[] = [
  { value: "buy", label: "Sold in game", is: (s) => (s.market?.buyShops ?? 0) > 0 },
  { value: "rent", label: "To rent in game", is: (s) => (s.market?.rentShops ?? 0) > 0 },
  { value: "store", label: "Pledge store only", is: (s) => inGame(s) === false && s.market?.storeUsd != null },
  { value: "none", label: "Not sold in game", is: (s) => inGame(s) === false },
];
export const CREW: { value: string; label: string; is: (n: number) => boolean }[] = [
  { value: "1", label: "Solo", is: (n) => n <= 1 },
  { value: "2-4", label: "2 to 4 crew", is: (n) => n >= 2 && n <= 4 },
  { value: "5+", label: "5 crew or more", is: (n) => n >= 5 },
];
export const PADS = ["XS", "S", "M", "L", "XL"];

export interface Narrowed {
  q: string;
  yours: boolean;
  get: string;
  maker: string;
  pad: string;
  crew: string;
}

/** What the bar above the list leaves of it. An edition of a ship is listed
 *  when it is yours or new or searched for; else its ship stands for it. */
export function narrow(list: readonly ListShip[], n: Narrowed): ListShip[] {
  const q = n.q.trim().toLowerCase();
  const get = GET.find((g) => g.value === n.get);
  const crew = CREW.find((c) => c.value === n.crew);
  return list.filter(
    (s) =>
      (!s.ship.base || s.owned > 0 || !!s.since || !!q) &&
      (!n.yours || s.owned > 0) &&
      (!get || get.is(s)) &&
      (!n.maker || groupOf(s.ship) === n.maker) &&
      (!n.pad || s.market?.pad === n.pad) &&
      (!crew || crew.is(s.ship.seats.crew)) &&
      (!q || holds(`${s.ship.name} ${s.ship.role ?? ""} ${s.ship.career ?? ""} ${s.ship.manufacturer ?? ""} ${s.kind}`, q)),
  );
}

export const inKind = (s: ListShip, kind: string, recent: readonly string[]) =>
  !kind || (kind === NEW ? !!s.since : kind === RECENT ? recent.includes(s.ship.guid) : s.kind === kind);

export const SORTS = [
  { value: "maker", label: "By maker" },
  { value: "class", label: "By shield size" },
  { value: "name", label: "Name" },
  { value: "alpha", label: "Most alpha" },
  { value: "dps", label: "Most dps" },
  { value: "armour", label: "Strongest armour" },
  { value: "shields", label: "Strongest shields" },
  { value: "hull", label: "Strongest hull" },
  { value: "speed", label: "Fastest" },
  { value: "size", label: "Largest" },
  { value: "cargo", label: "Most cargo" },
  { value: "crew", label: "Most crew" },
  { value: "buy", label: "In-game price" },
  { value: "store", label: "Pledge price" },
];

/** The list in its order and its groups. Yours lead where makers stand in
 *  their order; what was open lately keeps the order it was opened in.
 *  `turned`: a figure the other way round. */
export function groupShips(list: readonly ListShip[], sort: string, kind: string, yours: boolean, recent: readonly string[], fleet: Fleet | null, turned = false): { label: string; ships: ListShip[] }[] {
  const byName = (a: ListShip, b: ListShip) => a.ship.name.localeCompare(b.ship.name);
  /** By a figure; those without it last, whichever way it runs. */
  const by = (f: (s: ListShip) => number | null | undefined, up: boolean) => (a: ListShip, b: ListShip) => {
    const [x, y] = [f(a) ?? null, f(b) ?? null];
    if (x === null || y === null) return Number(x === null) - Number(y === null) || byName(a, b);
    return (up ? x - y : y - x) || byName(a, b);
  };
  const most = (f: (s: ListShip) => number | null | undefined) => by(f, turned);
  const least = (f: (s: ListShip) => number | null | undefined) => by(f, !turned);
  const one = (order: (a: ListShip, b: ListShip) => number) => (list.length ? [{ label: "", ships: [...list].sort(order) }] : []);
  switch (sort) {
    case "name":
      return one(byName);
    case "cargo":
      return one(most((s) => s.ship.cargo));
    case "crew":
      return one(most((s) => s.ship.seats.crew));
    case "buy":
      return one(least((s) => s.market?.buy?.price));
    case "store":
      return one(least((s) => s.market?.storeUsd));
    case "alpha":
    case "dps":
    case "armour":
    case "shields":
    case "hull":
    case "speed":
    case "size":
      return one(most((s) => fleet?.of(s.ship.guid)?.values[sort]));
    case "class": {
      const points = (s: ListShip) => fleet?.of(s.ship.guid)?.ratings.reduce((n, r) => n + (r.points ?? 0), 0);
      const classes = Map.groupBy(list, (s) => fleet?.classOf(s.ship.guid).id ?? "large");
      return CLASSES.flatMap((c) => (classes.has(c.id) ? [{ label: `${c.name}, ${c.note}`, ships: classes.get(c.id)!.sort(most(points)) }] : []));
    }
  }
  if (kind === RECENT) return one((a, b) => recent.indexOf(a.ship.guid) - recent.indexOf(b.ship.guid));
  const mine = yours ? [] : list.filter((s) => s.owned > 0);
  const rest = Map.groupBy(
    list.filter((s) => !mine.includes(s)),
    (s) => groupOf(s.ship),
  );
  return [
    ...(mine.length ? [{ label: "Yours", ships: mine.sort(byName) }] : []),
    ...[...rest].sort(([a], [b]) => byGroup(a, b)).map(([label, ships]) => ({ label, ships: ships.sort(byName) })),
  ];
}
