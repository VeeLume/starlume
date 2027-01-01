// Resources: stacks folded per material, in the unit it is held in (boxes in
// SCU, what is picked by hand in pieces, never mixed). Pure.

import { isBulk } from "./classify";
import type { ItemNode } from "./tree";

/** A stack's amount in its material's unit: SCU for bulk, pieces else. */
export function amountOf(n: ItemNode): number {
  const r = n.item.resource;
  if (!r) return 0;
  return isBulk(n) ? r.scu * n.item.stack : n.item.stack;
}
/** An amount in SCU as far as it matters. */
export const scu = (v: number) => (v > 0 && v < 0.01 ? "<0.01" : v.toFixed(v >= 100 ? 0 : v >= 10 ? 1 : 2));

/** From here on it is good stock. */
const GOOD = 500;
/** The lowest quality one can ask for. */
export const QUALITY_STEPS = [0, 300, 500, 700, 900];

export interface Material {
  key: string;
  name: string;
  bulk: boolean;
  nodes: ItemNode[];
  total: number;
  /** Boxes for bulk, pieces else. */
  units: number;
  /** Best quality; 0 when the material carries none (creature parts). */
  best: number;
  /** The amount at 500 or better. */
  good: number;
}

export const materialKey = (n: ItemNode) => `${isBulk(n) ? "box" : "hand"}|${n.item.resource?.name}`;

/** Stacks folded per material; with `min`, only those of that quality or
 *  better. */
export function materials(list: ItemNode[], min = 0): Material[] {
  const m = new Map<string, Material>();
  for (const n of list) {
    const r = n.item.resource;
    if (!r || r.quality < min) continue;
    const key = materialKey(n);
    let e = m.get(key);
    if (!e) m.set(key, (e = { key, name: r.name, bulk: isBulk(n), nodes: [], total: 0, units: 0, best: 0, good: 0 }));
    const a = amountOf(n);
    e.nodes.push(n);
    e.total += a;
    e.units += n.item.stack;
    e.best = Math.max(e.best, r.quality);
    if (r.quality >= GOOD) e.good += a;
  }
  return [...m.values()];
}

export const RESOURCE_SORTS = [
  { value: "best", label: "Best quality" },
  { value: "held", label: "Most held" },
  { value: "name", label: "Name" },
];
export function groupMaterials(list: Material[], sort: string): { label: string; list: Material[] }[] {
  const name = (a: Material, b: Material) => a.name.localeCompare(b.name);
  const order = (a: Material, b: Material) => (sort === "name" ? 0 : sort === "held" ? b.total - a.total : b.best - a.best) || name(a, b);
  return [
    { label: "In boxes", list: list.filter((m) => m.bulk).sort(order) },
    { label: "Picked by hand", list: list.filter((m) => !m.bulk).sort(order) },
  ].filter((g) => g.list.length);
}
