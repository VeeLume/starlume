// Crafting maths: what a recipe makes at the qualities picked for its
// materials, and how far your stock goes. Pure, and on this side of the IPC
// because it re-evaluates with every pick. Mirrors sc-crafting's evaluation.

import type { BlueprintSlotView, BlueprintStatView, MaterialView, StockStackView } from "$lib/bindings";
import { snapNearest, snapUp, stopsOf } from "$lib/quality";
import { effectText, evalModifier, heldAt, needOf } from "$lib/recipe";

export { evalModifier, heldAt } from "$lib/recipe";

export interface StatResult {
  /** The value as crafted; null when the item has no absolute figure. */
  value: number | null;
  /** Percent change; null when unchanged. */
  pct: number | null;
  /** Better for the item; null when unchanged or the direction is unclear. */
  improved: boolean | null;
}

/** A stat at each slot's quality. Factors add across slots (two -10% slots
 *  are -20%, not -19%): the game's rule, checked against scmdb. */
export function evalStat(stat: BlueprintStatView, slots: BlueprintSlotView[], qualities: number[]): StatResult {
  let factor = 1;
  let added = 0;
  if (stat.property != null) {
    slots.forEach((slot, i) => {
      for (const m of slot.modifiers) {
        if (m.property !== stat.property) continue;
        const e = evalModifier(m.ranges, qualities[i]);
        if (!e) continue;
        if (e.additive) added += e.value;
        else factor += e.value - 1;
      }
    });
  }
  const value = stat.base != null ? stat.base * factor + added : null;
  const changed = value != null && stat.base != null ? Math.abs(value - stat.base) > 1e-6 : Math.abs(factor - 1) > 1e-6;
  if (!changed) return { value, pct: null, improved: null };
  const pct = stat.base ? ((value! - stat.base) / Math.abs(stat.base)) * 100 : (factor - 1) * 100;
  const up = stat.base != null && value != null ? value > stat.base : factor > 1;
  return { value, pct, improved: stat.higherIsBetter == null ? null : up === stat.higherIsBetter };
}

// ── In words ──────────────────────────────────────────────────────────────

export function fmtValue(v: number, unit: string): string {
  const a = Math.abs(v);
  const s = a >= 100 ? v.toFixed(0) : a >= 1 ? v.toFixed(2) : v.toFixed(3);
  return `${(s.includes(".") ? s.replace(/\.?0+$/, "") : s).replace("-", "−")}${unit}`;
}

export function fmtTime(seconds: number | null): string {
  if (seconds == null) return "—";
  const s = Math.round(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}

/** An amount of a material: by volume, or by the piece. */
export function fmtAmount(amount: number, bulk: boolean): string {
  if (bulk) return `${amount > 0 && amount < 0.01 ? "under 0.01" : amount.toFixed(2)} SCU`;
  const n = Math.floor(amount + 1e-9);
  return `${n} ${n === 1 ? "piece" : "pieces"}`;
}

/** `Civilian B`, as the shops shelve a part; empty when it has neither. */
export function classText(b: { class: string | null; grade: number }): string {
  const grade = b.grade >= 1 && b.grade <= 4 ? "ABCD"[b.grade - 1] : "";
  return b.class ? `${b.class} ${grade}`.trim() : "";
}

/** "+3.0%", "−12.5%"; a second decimal where one would read as nothing. */
export const pctText = (p: number) => `${p > 0 ? "+" : "−"}${Math.abs(p).toFixed(Math.abs(p) < 0.05 ? 2 : 1)}%`;

/** "Max. Shield Strength" -> "Max. shield strength". */
const sentence = (t: string) => t.slice(0, 1) + t.slice(1).replace(/ \/ Shot$/, " a shot").replace(/ \/ s$/, " a second").replace(/ [A-Z][a-z]/g, (x) => x.toLowerCase());

export type Tone = "good" | "bad" | "";
const toneOf = (improved: boolean | null): Tone => (improved == null ? "" : improved ? "good" : "bad");

// ── What a quality does ───────────────────────────────────────────────────

/** What one or more effects of a material do at each of its qualities. */
export interface EffectLine {
  name: string;
  cells: { text: string; tone: Tone }[];
}

/** A material's effects at `steps`, those that always go together as one
 *  line. Read off the stat they move, so a line says what the result says:
 *  a lower minimum temperature is a drop, and a good one. */
export function effectLines(slot: BlueprintSlotView, stats: BlueprintStatView[], steps: number[]): EffectLine[] {
  const by = new Map<string, { names: string[]; cells: EffectLine["cells"] }>();
  for (const m of slot.modifiers) {
    if (!m.ranges.length) continue;
    const moved = stats.filter((s) => s.property != null && s.property === m.property);
    const stat = moved.find((s) => s.base) ?? moved[0];
    const cells = steps.map((q): EffectLine["cells"][number] => {
      const e = effectText(m, q);
      if (!e || e.up == null) return { text: "0", tone: "" };
      const r = stat && evalStat(stat, [{ ...slot, modifiers: [m] }], [q]);
      const tone = r ? toneOf(r.improved) : "";
      if (e.pct == null) return { text: e.factor.replace("-", "−").replace(/\.0$/, ""), tone };
      return { text: pctText(r?.pct ?? e.pct).replace(/(\d\d+)\.\d%/, (_, n) => `${n}%`), tone };
    });
    // The game says "impact force" for what the result calls damage.
    const name = moved.some((s) => s.label.includes("Damage")) && !m.name?.includes("Damage") ? "Damage" : sentence(m.name ?? "Effect");
    const key = JSON.stringify(cells);
    const twin = by.get(key);
    if (twin) twin.names.push(name);
    else by.set(key, { names: [name], cells });
  }
  return [...by.values()].map(({ names, cells }) => ({
    name:
      names.length === 1
        ? names[0]
        : names.every((n) => n.startsWith("Recoil"))
          ? "Recoil"
          : `${names[0]} and ${names.length - 1} more`,
    cells,
  }));
}

/** A line of what comes out; stats that share value and change are one. */
export interface OutcomeLine {
  name: string;
  before: string;
  after: string;
  change: string;
  /** The change in percent, for its bar; 0 without one. */
  percent: number;
  tone: Tone;
}

/** What comes out, by the sheet's groups. What changes stands first. */
export function outcome(stats: BlueprintStatView[], slots: BlueprintSlotView[], qualities: number[]): { name: string; lines: OutcomeLine[] }[] {
  const groups = new Map<string, OutcomeLine[]>();
  for (const s of stats) {
    const r = evalStat(s, slots, qualities);
    const line: OutcomeLine = {
      name: sentence(s.label),
      before: s.base == null ? "" : fmtValue(s.base, s.unit),
      after: r.value == null ? "" : fmtValue(r.value, s.unit),
      change: r.pct == null ? "" : pctText(r.pct),
      percent: r.pct ?? 0,
      tone: toneOf(r.improved),
    };
    const name = s.group ? sentence(s.group) : "";
    groups.set(name, [...(groups.get(name) ?? []), line]);
  }
  return [...groups].map(([name, lines]) => ({ name, lines: (name ? fold(lines) : lines).sort((a, b) => Number(!a.change) - Number(!b.change)) }));
}

/** Six damage types at one value are "All", five of them "All but stun". */
function fold(lines: OutcomeLine[]): OutcomeLine[] {
  const by = new Map<string, OutcomeLine[]>();
  for (const l of lines) {
    const key = [l.before, l.after, l.change].join("\u0000");
    by.set(key, [...(by.get(key) ?? []), l]);
  }
  return [...by.values()].map((same) => {
    if (same.length === 1) return same[0];
    const rest = lines.filter((l) => !same.includes(l));
    const name =
      rest.length === 0
        ? "All"
        : rest.length === 1 && same.length > 2
          ? `All but ${rest[0].name.toLowerCase()}`
          : same.map((l, i) => (i ? l.name.toLowerCase() : l.name)).join(", ");
    return { ...same[0], name };
  });
}

// ── What you hold ─────────────────────────────────────────────────────────

export type Stock = Map<string, StockStackView[]>;

export function stockIndex(stacks: StockStackView[]): Stock {
  const out: Stock = new Map();
  for (const s of stacks) {
    const list = out.get(s.name);
    if (list) list.push(s);
    else out.set(s.name, [s]);
  }
  return out;
}

/** What a recipe takes of one material, at a quality or better. */
export interface Need {
  name: string;
  amount: number;
  quality: number;
}

/** How many times your stock covers one of the needs. Others of the same
 *  material at its quality or above take from the same stacks. */
export function timesCovered(needs: Need[], i: number, stock: Stock): number {
  const { name, quality } = needs[i];
  const each = needs.filter((n) => n.name === name && n.quality >= quality).reduce((sum, n) => sum + n.amount, 0);
  return each > 0 ? Math.floor(heldAt(stock.get(name), quality) / each + 1e-9) : 0;
}

/** How many times your stock is enough for all of them. */
export const timesAll = (needs: Need[], stock: Stock) => (needs.length ? Math.min(...needs.map((_, i) => timesCovered(needs, i, stock))) : 0);

/** What a recipe takes at the least. */
const least = (materials: MaterialView[]): Need[] => materials.map((m) => ({ name: m.name, amount: needOf(m), quality: m.minQuality }));

/** How many crafts your stock is enough for, at the lowest quality. */
export const enoughFor = (materials: MaterialView[], stock: Stock) => timesAll(least(materials), stock);

/** The materials your stock is short of, at the lowest quality a recipe takes. */
export function lacking(materials: MaterialView[], stock: Stock): string[] {
  const needs = least(materials);
  return [...new Set(needs.filter((_, i) => timesCovered(needs, i, stock) < 1).map((n) => n.name))];
}

/** A slot's stock in words. */
export function stockText(stacks: StockStackView[] | undefined, need: Need, covered: boolean, bulk: boolean): string {
  const any = heldAt(stacks, 0);
  if (any <= 0) return "None in stock";
  const held = heldAt(stacks, need.quality);
  if (held <= 0) return `Best in stock is ${Math.max(...stacks!.map((s) => s.quality))}`;
  return covered ? `${fmtAmount(held, bulk)} in stock` : `Only ${fmtAmount(held, bulk)} in stock`;
}

// ── The qualities to pick from ────────────────────────────────────────────

/** The qualities a slot can be set to: those its material comes in, from the
 *  slot's own minimum up. Where the game names none but quality still does
 *  something, the least, the usual and the best; else none. */
export function stepsOf(slot: BlueprintSlotView, base: number): number[] {
  if (slot.bands.length) return stopsOf(slot.bands, slot.material.minQuality);
  if (!slot.modifiers.length) return [];
  return [...new Set([slot.material.minQuality, Math.max(base, slot.material.minQuality), 1000])];
}

export type Preset = "Min" | "Base" | "Best in stock" | "Max";
export const PRESETS: Preset[] = ["Min", "Base", "Best in stock", "Max"];

/** The quality a preset sets a slot to, for `count` crafts. Base aims at the
 *  quality of the item as sold where the material moves a stat; one that moves
 *  none needs no more than the recipe's floor (Rust: `SlotNeed::aim`). "Best
 *  in stock" is Base for a material you have too little of. */
export function presetQuality(preset: Preset, slot: BlueprintSlotView, base: number, stock: Stock, count = 1): number {
  const steps = stepsOf(slot, base);
  const { material } = slot;
  const neutral = snapUp(steps, slot.modifiers.length ? Math.max(base, material.minQuality) : material.minQuality);
  switch (preset) {
    case "Min":
      return steps[0] ?? material.minQuality;
    case "Max":
      return steps.at(-1) ?? material.minQuality;
    case "Best in stock":
      return steps.findLast((q) => heldAt(stock.get(material.name), q) >= needOf(material) * count - 1e-9) ?? neutral;
    default:
      return snapNearest(steps, neutral);
  }
}
