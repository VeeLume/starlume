// A part's two ratings among those of its type and size, the rule of
// `rating.ts`. A gun's shot counts in the kind it does most of its damage in;
// one that only does distortion has none, it does nothing to a hull. Pure.

import type { PartView, StatView } from "$lib/bindings";
import { POINT, middle, rate } from "./rating";

interface Measured {
  key: string;
  label: string;
  point: number;
  less: boolean;
  of: (stats: StatView[]) => number | null;
}
const stat = (stats: StatView[], key: string) => stats.find((s) => s.key === key)?.value ?? null;
const plain = (key: string, label: string, less = false): Measured => ({ key, label, point: POINT.part, less, of: (s) => stat(s, key) });
const shot = (s: StatView[]) => Math.max(stat(s, "dmgPhysical") ?? 0, stat(s, "dmgEnergy") ?? 0) || null;

const MEASURED: Record<string, Measured[]> = {
  WeaponGun: [
    { key: "alpha", label: "Alpha", point: POINT.alpha, less: false, of: shot },
    { key: "dps", label: "Dps", point: POINT.dps, less: false, of: (s) => (shot(s) ? stat(s, "dps") : null) },
  ],
  Shield: [plain("hp", "HP"), plain("delay", "Delay", true)],
  PowerPlant: [plain("output", "Pips"), plain("em", "EM", true)],
  Cooler: [plain("coolant", "Coolant"), plain("ir", "IR", true)],
  QuantumDrive: [plain("qspeed", "Speed"), plain("spool", "Spool", true)],
  Radar: [plain("aim", "Range"), plain("em", "EM", true)],
};
/** The heads over the two ratings of a type's parts; none for a type that is
 *  not rated. */
export const ratingHeads = (itemType: string | null | undefined): string[] => (MEASURED[itemType ?? ""] ?? []).map((m) => m.label);

export interface PartRating {
  key: string;
  label: string;
  /** 1 to 10; null for a dash. */
  points: number | null;
  /** How strong its ground is, 0 to 1. */
  strength: number;
  tip: string;
}
export type RatePart = (itemType: string | null | undefined, size: number, stats: StatView[]) => PartRating[];

export function rateParts(parts: readonly PartView[]): RatePart {
  const by = Map.groupBy(parts, (p) => `${p.itemType} ${p.size}`);
  const middles = new Map<string, (number | null)[]>();
  return (itemType, size, stats) => {
    const measured = MEASURED[itemType ?? ""];
    if (!measured) return [];
    const group = `${itemType} ${size}`;
    const list = by.get(group) ?? [];
    let mids = middles.get(group);
    if (!mids) {
      mids = measured.map((m) => middle(list.map((p) => m.of(p.stats))));
      middles.set(group, mids);
    }
    return measured.map((m, i) => {
      const points = rate(m.of(stats), mids[i], m.point, m.less);
      return {
        key: m.key,
        label: m.label,
        points,
        strength: points ? 0.08 + points * 0.07 : 0,
        tip: points
          ? `${m.label} ${points} of 10 among the ${list.length} of size ${size}${m.less ? ", less is better" : ""}`
          : mids[i] === null
            ? `Too few of size ${size} to compare`
            : `No ${m.label.toLowerCase()} to rate`,
      };
    });
  };
}
