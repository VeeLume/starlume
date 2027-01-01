// Every ship of the build as the Ships pages compare them: the class it
// belongs to, and its ratings there. A class is the size of shield a ship
// takes: it says what a ship can be fitted with, it is the same for everyone,
// and no ship sits on a border of it, which CIG's roles do not manage. The
// largest have no class of their own, they are too few. Pure.

import type { FleetShipView, ShipRowView } from "$lib/bindings";
import { fmtN } from "$lib/catalog/model";
import { armourSoaks, shieldsSoak, shotOf, targetArea, type Figures } from "./fight";
import { POINT, along, ends, middle, rate, type Ends } from "./rating";

export type ClassId = "vehicles" | "small" | "medium" | "large";
export const CLASSES: { id: ClassId; name: string; note: string }[] = [
  { id: "vehicles", name: "Vehicles", note: "ground and hover" },
  { id: "small", name: "Small ships", note: "size 1 shields" },
  { id: "medium", name: "Medium ships", note: "size 2 shields" },
  { id: "large", name: "Large ships", note: "size 3+ shields" },
];

export type Measure = "alpha" | "dps" | "armour" | "shields" | "hull" | "speed" | "size";
type Values = Record<Measure, number | null>;

const HUES: Record<Measure, string> = {
  alpha: "var(--hue-apricot)",
  dps: "var(--hue-rose)",
  armour: "var(--hue-apricot)",
  shields: "var(--hue-sky)",
  hull: "var(--hue-rose)",
  speed: "var(--hue-teal)",
  // Neither good nor bad: a large ship is easier to hit.
  size: "var(--muted-foreground)",
};
export const MEASURES: { id: Measure; label: string; hue: string; what: string }[] = [
  { id: "alpha", label: "Alpha", hue: HUES.alpha, what: "Damage of the strongest shot" },
  { id: "dps", label: "Dps", hue: HUES.dps, what: "All guns, over 30 seconds" },
  { id: "armour", label: "Armour", hue: HUES.armour, what: "Extra HP from armour" },
  { id: "shields", label: "Shields", hue: HUES.shields, what: "Shield HP. The rating includes resistances" },
  { id: "hull", label: "Hull", hue: HUES.hull, what: "HP of the vital parts" },
  { id: "speed", label: "Speed", hue: HUES.speed, what: "Top speed" },
  { id: "size", label: "Size", hue: HUES.size, what: "Average of front, side and top" },
];

/** One measure of one ship, ready to show. */
export interface Rating {
  id: Measure;
  label: string;
  hue: string;
  /** 1 to 10, in its class; null for none, and for its size, which is shown
   *  and not rated. */
  points: number | null;
  /** What stands on it: the points, "1.4×" for a size, a dash. */
  text: string;
  /** How strong its ground is, 0 to 1. */
  strength: number;
  /** The figure behind it: "265 per shot". */
  raw: string;
  /** Where it stands among all ships, 0 to 1. */
  among: number | null;
  value: number | null;
  /** What is measured, and what is typical for the class. */
  tip: string;
}

/** What a measure is taken of. A gun that only does distortion has no shot
 *  here: it does nothing to a hull. */
export function valuesOf(f: Figures): Values {
  const or = (v: number | null | undefined) => (v && Number.isFinite(v) ? v : null);
  return {
    alpha: or(Math.max(0, ...f.guns.map((g) => shotOf(g.shot)))),
    dps: or(f.guns.reduce((n, g) => n + g.window, 0)),
    armour: or(armourSoaks(f)),
    shields: f.shieldHealth ? or(shieldsSoak(f)) : null,
    hull: or(f.vitalHealth),
    speed: or(f.navSpeed),
    size: or(f.dimensions && targetArea(f.dimensions)),
  };
}

/** "13,400" as "13.4k": where the exact figure says no more. */
export function short(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1)}M`;
  if (n >= 1e4) return `${Math.round(n / 1e3)}k`;
  return fmtN(n);
}

const FIGURE: Record<Measure, (v: number) => string> = {
  alpha: (v) => `${short(v)} per shot`,
  dps: (v) => `${short(v)} dps`,
  armour: (v) => `+${short(v)} HP`,
  shields: (v) => `${short(v)} HP`,
  hull: (v) => `${short(v)} HP`,
  speed: (v) => `${fmtN(v)} m/s`,
  size: (v) => `${fmtN(v)} m²`,
};
const WITHOUT: Record<Measure, string> = { alpha: "no guns", dps: "no guns", armour: "none", shields: "none", hull: "no data", speed: "no data", size: "no data" };
const rawOf = (id: Measure, value: number | null, f: Figures) => (value === null ? WITHOUT[id] : FIGURE[id](id === "shields" ? f.shieldHealth : value));

const times = (x: number) => `${x >= 9.95 ? Math.round(x) : x.toFixed(1)}×`;

export interface ShipClass {
  id: ClassId;
  name: string;
  /** "size 3+ shields". */
  note: string;
  /** How many ships it compares. */
  count: number;
}

export interface RatedShip {
  figures: FleetShipView;
  values: Values;
  cls: ShipClass;
  ratings: Rating[];
}

export interface Fleet {
  /** How many ships are compared. */
  count: number;
  /** Their figures, every hull once. */
  hulls: readonly FleetShipView[];
  of(guid: string): RatedShip | null;
  /** The class a ship is in. */
  classOf(guid: string): ShipClass;
  /** Its ratings with other parts than it comes with. */
  rate(guid: string, f: Figures): Rating[];
}

function classId(row: Pick<ShipRowView, "ground" | "gravlev">, shieldSize: number | null): ClassId {
  if (row.ground || row.gravlev || shieldSize === 0) return "vehicles";
  return shieldSize === 1 ? "small" : shieldSize === 2 ? "medium" : "large";
}

/** The ships compared among each other: every hull once, an edition of one is
 *  rated against them. */
export function fleetOf(ships: readonly FleetShipView[], rows: readonly ShipRowView[]): Fleet {
  const row = new Map(rows.map((r) => [r.guid, r]));
  const all = ships.flatMap((figures) => {
    const r = row.get(figures.guid);
    return r ? [{ figures, hull: !r.base, cls: classId(r, figures.shieldSize), values: valuesOf(figures) }] : [];
  });
  const hulls = all.filter((s) => s.hull);
  const ids = MEASURES.map((m) => m.id);
  const over = <T>(list: typeof all, f: (values: (number | null)[]) => T) => Object.fromEntries(ids.map((id) => [id, f(list.map((s) => s.values[id]))])) as Record<Measure, T>;
  const classes = new Map(
    CLASSES.map((c) => {
      const list = hulls.filter((s) => s.cls === c.id);
      return [c.id, { cls: { ...c, count: list.length } satisfies ShipClass, middle: over(list, middle) }];
    }),
  );
  const bars: Record<Measure, Ends | null> = over(hulls, ends);

  const ratingsOf = (id: ClassId, f: Figures): Rating[] => {
    const c = classes.get(id)!;
    const values = valuesOf(f);
    return MEASURES.map((m): Rating => {
      const value = values[m.id];
      const mid = c.middle[m.id];
      const base = { id: m.id, label: m.label, hue: m.hue, value, raw: rawOf(m.id, value, f), among: along(value, bars[m.id]) };
      // The shields' middle counts resistances, the figure on the tile does not.
      const tip = mid && m.id !== "shields" ? `${m.what}. Typical: ${FIGURE[m.id](mid)}` : m.what;
      if (m.id === "size") {
        const x = value && mid ? value / mid : null;
        return { ...base, points: null, text: x ? times(x) : "–", strength: 0.16, tip };
      }
      const points = rate(value, mid, POINT[m.id]);
      return { ...base, points, text: points ? String(points) : "–", strength: points ? 0.08 + points * 0.07 : 0, tip };
    });
  };

  const by = new Map(all.map((s) => [s.figures.guid, s]));
  const rated = new Map<string, RatedShip>();
  return {
    count: hulls.length,
    hulls: hulls.map((s) => s.figures),
    classOf: (guid) => classes.get(by.get(guid)?.cls ?? "large")!.cls,
    rate: (guid, f) => ratingsOf(by.get(guid)?.cls ?? "large", f),
    of(guid) {
      const s = by.get(guid);
      if (!s) return null;
      let r = rated.get(guid);
      if (!r) {
        r = { figures: s.figures, values: s.values, cls: classes.get(s.cls)!.cls, ratings: ratingsOf(s.cls, s.figures) };
        rated.set(guid, r);
      }
      return r;
    },
  };
}
