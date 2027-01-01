// What the guns of a ship do to every other one: which shots get past the
// armour, and how long the shields and the hull last. Pure.

import type { FleetShipView, ShipRowView } from "$lib/bindings";
import { damages, dpsOf, kindOf, KINDS, shotOf, timesAgainst, type Figures, type Gun, type Kind } from "./fight";
import { shipKind } from "./list";

export interface TargetGun {
  gun: Gun;
  kind: Kind | null;
  /** One shot's damage to a hull. */
  alpha: number;
  /** A column's head: "Attrition-5". */
  short: string;
  /** How many of the ships it damages. */
  hurts: number;
}
export interface Target {
  ship: ShipRowView;
  kind: string;
  figures: FleetShipView;
  /** Per gun: its shot gets past the armour. */
  by: boolean[];
  shields: number | null;
  hull: number | null;
}

export const armourOf = (f: Pick<Figures, "deflection">, kind: Kind) => f.deflection?.[kind] ?? 0;

export function targetsOf(guns: readonly Gun[], ships: readonly FleetShipView[], rows: readonly ShipRowView[]): { guns: TargetGun[]; targets: Target[]; hurts: number } {
  const row = new Map(rows.map((r) => [r.guid, r]));
  const targets = ships.flatMap((figures): Target[] => {
    const ship = row.get(figures.guid);
    if (!ship) return [];
    const t = timesAgainst(guns, figures);
    return [{ ship, kind: shipKind(ship), figures, by: guns.map((g) => damages(g.shot, figures)), shields: t.shields, hull: t.hull }];
  });
  return {
    targets,
    guns: guns.map((gun, i) => ({
      gun,
      kind: kindOf(gun.shot),
      alpha: kindOf(gun.shot) ? shotOf(gun.shot) : 0,
      short: gun.name.split(" ").find((w) => /\d|^[A-Z]{2}/.test(w)) ?? gun.name.split(" ")[0],
      hurts: targets.filter((t) => t.by[i]).length,
    })),
    hurts: targets.filter((t) => t.by.some(Boolean)).length,
  };
}

/** The targets by which guns damage them, the most guns first; what lasts
 *  longest leads each. */
export function groupTargets(targets: readonly Target[], guns: readonly TargetGun[]): { label: string; list: Target[] }[] {
  const groups = Map.groupBy(targets, (t) => t.by.map(Number).join(""));
  const named = (by: boolean[]) => {
    const names = guns.filter((_, i) => by[i]).map((g) => g.short);
    if (!names.length) return "No gun";
    if (names.length === guns.length) return guns.length > 1 ? "Every gun" : names[0];
    return names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0];
  };
  const longer = (a: number | null, b: number | null) => (a === b ? 0 : (b ?? Infinity) - (a ?? Infinity));
  return [...groups.values()]
    .map((list) => ({ label: named(list[0].by), n: list[0].by.filter(Boolean).length, list: [...list].sort((a, b) => longer(a.hull, b.hull) || longer(a.shields, b.shields) || a.ship.name.localeCompare(b.ship.name)) }))
    .sort((a, b) => b.n - a.n || b.list.length - a.list.length);
}

/** Dps of the guns whose shots get past the armour, of all of them. */
export function dpsShare(guns: readonly Gun[], f: Figures): { does: number; all: number } {
  const sum = (list: readonly Gun[]) => list.reduce((n, g) => n + KINDS.reduce((d, k) => d + dpsOf(g, k), 0), 0);
  return { does: sum(guns.filter((g) => damages(g.shot, f))), all: sum(guns) };
}

/** Armour from the thinnest to the thickest on a log scale, 0 to 1. */
export interface Scale {
  at: (v: number) => number;
  marks: number[];
}
export function scaleOf(targets: readonly Target[], guns: readonly TargetGun[]): Scale {
  const all = [...targets.flatMap((t) => KINDS.map((k) => armourOf(t.figures, k))), ...guns.map((g) => g.alpha)].filter((v) => v > 0);
  const [lo, hi] = [Math.log(Math.min(...all, 5)), Math.log(Math.max(...all, 100) * 1.15)];
  const at = (v: number) => (v <= 0 ? 0 : Math.min(1, Math.max(0, (Math.log(v) - lo) / (hi - lo))));
  return { at, marks: [10, 30, 100, 300, 1000, 3000, 10000].filter((v) => Math.log(v) < hi) };
}
/** The ships whose armour lies there, the thinnest first, and whether the shot
 *  gets past it. A bar holds only ships of one answer. */
export function barsOf(targets: readonly Target[], gun: TargetGun, i: number, scale: Scale, n = 56): { x: number; ships: Target[]; hit: boolean }[] {
  const kind = gun.kind ?? "physical";
  const byArmour = [...targets].sort((a, b) => armourOf(a.figures, kind) - armourOf(b.figures, kind) || a.ship.name.localeCompare(b.ship.name));
  const bins = Map.groupBy(byArmour, (t) => `${Math.min(n - 1, Math.floor(scale.at(armourOf(t.figures, kind)) * n))} ${t.by[i]}`);
  return [...bins].map(([key, list]) => ({ x: Number(key.split(" ")[0]) / n, ships: list, hit: list[0].by[i] }));
}

/** "3 s", "2:10 min", "1 h 4 min". */
export function timeText(s: number | null): string {
  if (s === null) return "–";
  if (s < 1) return s === 0 ? "none" : "<1 s";
  if (s < 90) return `${Math.round(s)} s`;
  if (s < 3600) return `${Math.round(s / 60)} min`;
  return `${Math.floor(s / 3600)} h ${Math.round((s % 3600) / 60)} min`;
}
