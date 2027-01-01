// Ships or loadouts side by side: the rows, what is best in each, and the
// parts that differ. Pure.

import type { ShipMarketView, ShipPageView, ShipRowView, SlotView, SystemView } from "$lib/bindings";
import { damages, figuresOfPage, kindOf, shotOf, targetArea, type Figures } from "./fight";

export interface Side {
  ship: ShipRowView;
  page: ShipPageView;
  figures: Figures;
  market: ShipMarketView | null;
  /** How many of the ships its guns damage. */
  hurts: number;
}
export function sideOf(ship: ShipRowView, page: ShipPageView, market: ShipMarketView | null, hulls: readonly Pick<Figures, "deflection">[]): Side {
  const figures = figuresOfPage(page);
  return { ship, page, figures, market, hurts: hulls.filter((h) => figures.guns.some((g) => damages(g.shot, h))).length };
}

type Get = (s: Side) => number | null | undefined;
export interface Row {
  key: string;
  label: string;
  hint?: string;
  better: 1 | -1 | 0;
  get: Get;
  fmt: (v: number) => string;
}
export interface RowGroup {
  id: string;
  label: string;
  rows: Row[];
}
const num = (digits = 0) => (v: number) => v.toLocaleString("en-US", { maximumFractionDigits: digits });
const pct = (v: number) => `${Math.round(v * 100)}%`;
const mmss = (v: number) => `${Math.floor(v / 60)}:${String(Math.round(v % 60)).padStart(2, "0")}`;
const row = (key: string, label: string, better: Row["better"], get: Get, fmt: Row["fmt"] = num(), hint?: string): Row => ({ key, label, better, get, fmt, hint });
const sum = (s: Side, of: (g: ShipPageView["guns"][number]) => number | null) => s.page.guns.reduce((n, g) => n + (of(g) ?? 0), 0);

export const ROWS: RowGroup[] = [
  {
    id: "weapons",
    label: "Weapons",
    rows: [
      row("alpha", "Alpha", 1, (s) => Math.max(0, ...s.figures.guns.filter((g) => kindOf(g.shot)).map((g) => shotOf(g.shot))), num(), "The hardest shot of its guns"),
      row("window", "Dps over 30 s", 1, (s) => sum(s, (g) => g.window)),
      row("sustained", "Dps sustained", 1, (s) => sum(s, (g) => g.sustained)),
      row("burst", "Dps burst", 1, (s) => sum(s, (g) => g.burst)),
      row("hurts", "Ships it can damage", 1, (s) => s.hurts, num(), "Ships whose armour one of its guns gets past"),
      row("missiles", "Missiles", 1, (s) => s.page.summary.missiles?.count ?? 0),
    ],
  },
  {
    id: "defence",
    label: "Defence",
    rows: [
      row("shield", "Shield HP", 1, (s) => s.figures.shieldHealth),
      row("regen", "Shield HP a second", 1, (s) => s.page.power?.shieldRegen ?? s.page.summary.shieldRegenMax),
      row("armourP", "Armour, ballistic", 1, (s) => s.figures.deflection?.physical, num(), "A shot has to do more than this, or it does nothing"),
      row("armourE", "Armour, energy", 1, (s) => s.figures.deflection?.energy, num(), "A shot has to do more than this, or it does nothing"),
      row("armourHp", "Armour HP", 1, (s) => s.figures.armorHealth),
      row("hull", "Hull HP", 1, (s) => s.figures.vitalHealth, num(), "Of the parts it is lost without"),
      row("takesP", "Hull takes, ballistic", -1, (s) => s.figures.hullDamage?.physical, pct, "Of a hit that gets past the armour"),
      row("takesE", "Hull takes, energy", -1, (s) => s.figures.hullDamage?.energy, pct, "Of a hit that gets past the armour"),
      row("target", "Size as a target, m²", -1, (s) => (s.figures.dimensions ? targetArea(s.figures.dimensions) : null)),
    ],
  },
  {
    id: "flight",
    label: "Flight",
    rows: [
      row("scm", "Combat speed, m/s", 1, (s) => s.page.summary.flight?.scmSpeed),
      row("boost", "Boost, m/s", 1, (s) => s.page.summary.flight?.boostForward),
      row("nav", "Top speed, m/s", 1, (s) => s.page.summary.flight?.navSpeed),
      row("pitch", "Pitch, °/s", 1, (s) => s.page.summary.flight?.rotation[0]),
      row("yaw", "Yaw, °/s", 1, (s) => s.page.summary.flight?.rotation[1]),
      row("roll", "Roll, °/s", 1, (s) => s.page.summary.flight?.rotation[2]),
      row("forward", "Acceleration, m/s²", 1, (s) => s.page.summary.flight?.acceleration?.forward, num(1)),
      row("jump", "32 Gm jump", -1, (s) => s.page.summary.quantum?.times[64]?.[1], mmss),
      row("range", "Quantum range, Gm", 1, (s) => s.page.summary.quantum?.rangeGm),
    ],
  },
  {
    id: "signature",
    label: "Power and signature",
    rows: [
      row("pips", "Pips to give out", 1, (s) => s.page.power?.supply),
      row("cooling", "Cooling in use", -1, (s) => s.page.power?.cooling, pct),
      row("em", "EM", -1, (s) => s.page.power?.em),
      row("ir", "IR", -1, (s) => s.page.power?.ir),
      row("nose", "Cross-section, nose", -1, (s) => s.page.summary.crossSection?.[1]),
      row("flank", "Cross-section, flank", -1, (s) => s.page.summary.crossSection?.[0]),
    ],
  },
  {
    id: "room",
    label: "Cargo and crew",
    rows: [
      row("cargo", "Cargo, SCU", 1, (s) => s.page.summary.storage?.cargo ?? 0),
      row("crew", "Seats with a role", 0, (s) => s.page.summary.crew.crew),
      row("passengers", "Passenger seats", 1, (s) => s.page.summary.crew.passengers),
      row("length", "Length, m", 0, (s) => s.figures.dimensions?.[1]),
      row("buy", "Price in game, aUEC", -1, (s) => s.market?.buy?.price),
      row("store", "Pledge store, $", -1, (s) => s.market?.storeUsd),
    ],
  },
];

export interface Cell {
  value: number | null;
  text: string;
  best: boolean;
  /** Of the highest in its row, 0 to 1. */
  share: number;
}
export interface ComparedRow {
  row: Row;
  cells: Cell[];
  /** Not the same for all. */
  differs: boolean;
}
export function compareRow(r: Row, sides: readonly Side[]): ComparedRow | null {
  const values = sides.map((s) => r.get(s) ?? null);
  const known = values.filter((v): v is number => v !== null);
  if (!known.some((v) => v !== 0)) return null;
  const texts = values.map((v) => (v === null ? "–" : r.fmt(v)));
  const differs = new Set(texts).size > 1;
  const high = Math.max(...known);
  const best = r.better > 0 ? high : Math.min(...known);
  const bestText = r.fmt(best);
  return {
    row: r,
    differs,
    cells: values.map((value, i) => ({ value, text: texts[i], best: differs && r.better !== 0 && texts[i] === bestText, share: value && high > 0 ? value / high : 0 })),
  };
}

/** What is fitted, system by system, the same parts counted. */
export interface PartLine {
  item: string;
  name: string;
  size: number;
  count: number;
}
const SHOWN: { id: string; label: string; systems: SystemView[]; types?: string[] }[] = [
  { id: "guns", label: "Guns", systems: ["weapons"], types: ["WeaponGun"] },
  { id: "turrets", label: "Turret guns", systems: ["turrets"], types: ["WeaponGun"] },
  { id: "missiles", label: "Missiles", systems: ["missiles", "turrets", "weapons"], types: ["Missile"] },
  { id: "shields", label: "Shields", systems: ["shields"] },
  { id: "power", label: "Power plants", systems: ["powerPlants"] },
  { id: "coolers", label: "Coolers", systems: ["coolers"] },
  { id: "quantum", label: "Quantum", systems: ["quantum"] },
  { id: "radar", label: "Radar", systems: ["radar"] },
];
export interface PartRow {
  id: string;
  label: string;
  sides: PartLine[][];
  differs: boolean;
}
export function compareParts(pages: readonly ShipPageView[]): PartRow[] {
  const linesOf = (page: ShipPageView, systems: SystemView[], types?: string[]) => {
    const lines = new Map<string, PartLine>();
    const walk = (slots: readonly SlotView[], system: SystemView | null) => {
      for (const s of slots) {
        const at = system ?? s.system;
        if (s.item && systems.includes(at) && (types ? types.includes(s.itemType ?? "") : true)) {
          const line = lines.get(s.item);
          if (line) line.count++;
          else lines.set(s.item, { item: s.item, name: s.name ?? "", size: s.size, count: 1 });
        }
        walk(s.children, at === "other" ? null : at);
      }
    };
    walk(page.slots, null);
    return [...lines.values()].sort((a, b) => b.size - a.size || a.name.localeCompare(b.name));
  };
  return SHOWN.map((g) => {
    const sides = pages.map((p) => linesOf(p, g.systems, g.types));
    return { id: g.id, label: g.label, sides, differs: new Set(sides.map((l) => l.map((x) => `${x.count} ${x.item}`).join())).size > 1 };
  }).filter((r) => r.sides.some((l) => l.length));
}
/** How many metres the widest of the drawings shows, so that all are at one
 *  scale, and the step of the lines behind them. */
export function metresWide(dims: readonly (readonly [number, number, number] | null)[], side: boolean, aspect: number): { wide: number; step: number } {
  const most = (i: number) => Math.max(1, ...dims.map((d) => d?.[i] ?? 0));
  const wide = Math.max(most(1), most(side ? 2 : 0) * aspect) * 1.08;
  return { wide, step: [1, 2, 5, 10, 20, 50, 100, 200].find((s) => wide / s <= 8) ?? 500 };
}
