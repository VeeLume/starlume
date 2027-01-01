// What a part that fits does to the ship, where one gets it, and how the
// options are sorted and narrowed, for the part picker. Pure.

import type { CandidateView, OfferView, TourView } from "$lib/bindings";
import { damageType, figuresFor, show, SIGNALS, type Figure } from "../figures";

export const stat = (c: CandidateView, key: string) => c.stats.find((s) => s.key === key)?.value ?? null;
export const count = (v: number) => Math.round(v).toLocaleString("en-US");
const mmss = (v: number) => `${Math.floor(v / 60)}:${String(Math.round(v % 60)).padStart(2, "0")}`;
const percent = (v: number) => `${Math.round(v * 100)}%`;

/** A figure of the ship with the part in it. */
export interface ShipFigure {
  key: string;
  label: string;
  /** Under its change in the list. */
  unit: string;
  hint?: string;
  better: 1 | -1;
  get: (c: CandidateView) => number | null;
  fmt: (v: number) => string;
  /** A change of it. */
  by: (d: number) => string;
}
const ship = (key: string, label: string, unit: string, better: 1 | -1, get: ShipFigure["get"], fmt = count, by = fmt, hint?: string): ShipFigure => ({ key, label, unit, better, get, fmt, by, hint });
const seconds = (d: number) => `${Math.round(d)} s`;

/** The ship's figures a type of part moves, the one it is fitted for first. */
export function shipFigures(itemType: string, o: { tour: TourView | null; coolantAsked: number | null }): ShipFigure[] {
  const own = (): ShipFigure[] => {
    switch (itemType) {
      case "WeaponGun":
        // The pool feeds every gun alike: a hungrier one starves them all.
        return [
          ship("gunDps", "Dps sustained", "ship dps", 1, (c) => c.impact.gunDps),
          ship("gunPower", "Power the guns get", "gun power", 1, (c) => c.impact.gunPower, percent),
        ];
      case "Shield":
        return [ship("shieldHealth", "Shield HP", "ship HP", 1, (c) => c.impact.shieldHealth)];
      case "PowerPlant":
        // Power-on hands out every pip: the supply is what a plant changes.
        return [ship("supply", "Pips to give out", "ship pips", 1, (c) => c.impact.supply)];
      case "Cooler":
        return [
          ship("cooling", "Cooling in use", "cooling used", -1, (c) => c.impact.cooling, percent),
          ...(o.coolantAsked
            ? [
                ship(
                  "alone",
                  "One cooler alone",
                  "of one cooler",
                  -1,
                  (c) => {
                    const made = stat(c, "coolant");
                    return made ? o.coolantAsked! / made : null;
                  },
                  percent,
                  percent,
                  "What the ship asks for now over what this cooler makes at full power. At 100% or less it carries the ship by itself.",
                ),
              ]
            : []),
        ];
      case "QuantumDrive":
        return [
          ship("q32", "32 Gm jump", "for 32 Gm", -1, (c) => c.impact.quantum32Gm, mmss, seconds),
          ship("q60", "60 Gm jump", "for 60 Gm", -1, (c) => c.impact.quantum60Gm, mmss, seconds),
          ...(o.tour
            ? [
                ship("tour", `${o.tour.planet} moons`, "for the moons", -1, (c) => c.impact.quantumTour, mmss, seconds, `${o.tour.legs} hops, ${o.tour.gm.toFixed(1)} Gm in all, with the cooldown before every next hop`),
              ]
            : []),
          ship("range", "Range, Gm", "Gm range", 1, (c) => c.impact.quantumRangeGm),
        ];
      default:
        return [];
    }
  };
  return [...own(), ship("em", "EM", "ship EM", -1, (c) => c.impact.em), ship("ir", "IR", "ship IR", -1, (c) => c.impact.ir)];
}

/** The three figures a type's options show in the list, past what is rated. */
const IN_LIST: Record<string, string[]> = {
  WeaponGun: ["alpha", "speed", "range"],
  Shield: ["hp", "delay", "regen"],
  PowerPlant: ["output", "emPip"],
  Cooler: ["coolant", "coolPip", "power"],
  Radar: ["aim", "aimPip", "power"],
  QuantumDrive: ["qspeed", "spool", "cooldown"],
  Missile: ["damage", "lockRange", "speed"],
};
/** The type's figures that at least one option has. */
export const figuresOf = (list: readonly CandidateView[]): Figure[] => figuresFor(list[0]?.itemType ?? "").filter((f) => list.some((c) => f.get(c.stats) !== null));
export function inList(itemType: string, figures: readonly Figure[]): Figure[] {
  const keys = IN_LIST[itemType];
  return keys ? keys.flatMap((k) => figures.find((f) => f.key === k) ?? []) : figures.slice(0, 3);
}
/** What stands under a figure in the list. */
const UNDER: Record<string, string> = { alpha: "a shot", range: "m range", hp: "HP", delay: "s after a hit", regen: "HP/s", output: "pips", emPip: "EM per pip", coolant: "coolant", coolPip: "per pip", power: "pips", aim: "m aim", aimPip: "m per pip", spool: "s spool", cooldown: "s cooldown", damage: "damage", lockRange: "m lock" };
export const under = (f: Figure) => UNDER[f.key] ?? (f.unit || f.label.toLowerCase());
export const bare = (f: Figure, v: number | null) => (v === null ? "–" : f.text ? show(f, v) : v.toLocaleString("en-US", { maximumFractionDigits: f.digits }));

// ── Where to get it ─────────────────────────────────────────────────────────
/** Copies lying loose in your own storage, free to fit. */
export const held = (c: CandidateView) => (c.owned ?? []).reduce((n, o) => n + o.count, 0);
/** What players ask for the plain item: now when anything is listed, else this
 *  week's or month's. A crafted tier's price is single listings. */
export function asked(c: CandidateView): number | null {
  const sell = c.market.find((m) => m.side === "sell" && m.tier === 0);
  return sell ? sell.now || sell.week || sell.month || null : null;
}
export const price = (c: CandidateView) => c.shops[0]?.price ?? asked(c);
/** A shop's place, smallest first. */
export const placeOf = (o: OfferView) => (o.place ? o.place.split(" · ") : [o.terminal]);
export interface Source {
  value: string;
  from: string;
  have?: boolean;
  none?: boolean;
}
export function sourceOf(c: CandidateView): Source {
  const n = held(c);
  if (n) {
    const at = c.owned!;
    return { value: `You hold ${n}`, from: at.length > 1 ? `${at[0].place} +${at.length - 1}` : at[0].place, have: true };
  }
  if (c.shops.length) return { value: count(c.shops[0].price), from: `in ${placeOf(c.shops[0])[0]}` };
  const ask = asked(c);
  return ask ? { value: count(ask), from: "from players" } : { value: "Not sold", from: "in shops", none: true };
}

// ── Narrowing ───────────────────────────────────────────────────────────────
const CLASSES = ["Military", "Stealth", "Competition", "Civilian", "Industrial"];
const GRADES = ["A", "B", "C", "D"];
export const gradeOf = (c: { grade: number }) => GRADES[c.grade - 1] ?? "";
const GUNS = ["Cannon", "Gatling", "Repeater", "Scattergun"];
export const gunKind = (c: CandidateView) => (c.itemType === "WeaponGun" ? (GUNS.find((g) => c.name.includes(g)) ?? "Other") : "");

export interface Facet {
  id: string;
  label: string;
  of: (c: CandidateView) => string;
  order: string[];
}
const FACETS: Facet[] = [
  { id: "kind", label: "Kind", of: gunKind, order: [...GUNS, "Other"] },
  { id: "damage", label: "Damage", of: (c) => (c.itemType === "WeaponGun" ? damageType(c.stats) : ""), order: ["Ballistic", "Energy", "Distortion"] },
  { id: "tracking", label: "Tracking", of: (c) => SIGNALS[stat(c, "tracking") ?? -1] ?? "", order: SIGNALS },
  { id: "class", label: "Class", of: (c) => c.class ?? "", order: CLASSES },
  // A gun's grade never tells two apart.
  { id: "grade", label: "Grade", of: (c) => (c.itemType === "WeaponGun" ? "" : gradeOf(c)), order: GRADES },
  { id: "size", label: "Size", of: (c) => `S${c.size}`, order: Array.from({ length: 13 }, (_, i) => `S${i}`) },
];
/** What tells these options apart: only what has two values or more. */
export const facetsOf = (list: readonly CandidateView[]) =>
  FACETS.map((f) => {
    const have = new Set(list.map(f.of));
    return { ...f, values: f.order.filter((v) => have.has(v)) };
  }).filter((f) => f.values.length > 1);
/** What a part is, under its name. */
export const whatIs = (c: CandidateView) => (c.itemType === "WeaponGun" ? [damageType(c.stats), gunKind(c)] : [[c.class, gradeOf(c)].filter(Boolean).join(" "), SIGNALS[stat(c, "tracking") ?? -1] ?? ""]).filter((x) => x && x !== "Other");

// ── Sorting ─────────────────────────────────────────────────────────────────
/** The way the shops shelve parts: by class, then grade. */
const shelf = (c: CandidateView) => {
  const i = c.class ? CLASSES.indexOf(c.class) : -1;
  return (i < 0 ? CLASSES.length : i) * 10 + c.grade;
};
export interface Order {
  key: string;
  label: string;
  better: number;
  get: (c: CandidateView) => number | null;
}
/** What the list can be sorted by. */
export function ordersOf(list: readonly CandidateView[], figures: readonly Figure[], ships: readonly ShipFigure[]): Order[] {
  const some = (o: Order) => list.some((c) => o.get(c) !== null);
  return [
    ...figures.filter((f) => f.better !== 0).map((f) => ({ key: f.key, label: f.label, better: f.better, get: (c: CandidateView) => f.get(c.stats) })),
    ...ships.map((f) => ({ key: `ship:${f.key}`, label: `Ship: ${f.label}`, better: f.better, get: f.get })),
    { key: "price", label: "Price", better: -1, get: price },
    { key: "class", label: "Class and grade", better: -1, get: shelf },
  ].filter(some);
}
/** The figure a type is chosen by, where its list starts. */
const FIRST: Record<string, string> = { WeaponGun: "ship:gunDps", Shield: "hp", PowerPlant: "output", Cooler: "coolant", Radar: "aimPip", QuantumDrive: "ship:q32", Missile: "damage", WeaponDefensive: "ammo", FuelTank: "capacity", QuantumFuelTank: "capacity" };
export const firstOrder = (itemType: string, orders: readonly Order[]) => orders.find((o) => o.key === FIRST[itemType]) ?? orders.find((o) => o.key === "class") ?? orders[0];
/** The best first; without the figure last, whichever way it runs. */
export function sorted(list: readonly CandidateView[], order: Order | undefined, down: boolean): CandidateView[] {
  const dir = (order && order.better < 0 ? -1 : 1) * (down ? 1 : -1);
  return [...list].sort((a, b) => {
    const [x, y] = [order?.get(a) ?? null, order?.get(b) ?? null];
    if (x === null || y === null) return Number(x === null) - Number(y === null) || shelf(a) - shelf(b);
    return (y - x) * dir || shelf(a) - shelf(b) || a.name.localeCompare(b.name);
  });
}
