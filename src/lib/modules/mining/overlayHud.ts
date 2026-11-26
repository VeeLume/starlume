// What the overlay's mining layer draws (decision 01a21715, board
// Overlay2Panels): the steps as rows on the rock plate, and on the live
// plate the instruction, the next change and the steps as a thin bar.
// Pure functions over the solve's steps (format.ts `steps`), the live
// charge and the live throttle (overlay_mining.rs).

import type { GuideView } from "$lib/bindings";
import type { Step, StepTone } from "./format";

/** A setting as the HUD shows it: a throttle percent, the minimum, or the
 *  beam off. */
export type Setting = { kind: "pct"; pct: number } | { kind: "min" } | { kind: "off" };

/** The setting a step's instruction names; `null` for one with none (the
 *  overcharge, a window out of reach). */
export function settingOf(act: string): Setting | null {
  if (/minimum/i.test(act)) return { kind: "min" };
  if (/beam/i.test(act)) return { kind: "off" };
  const m = /(\d+)%/.exec(act);
  return m ? { kind: "pct", pct: Number(m[1]) } : null;
}

export type Hue = "up" | "good" | "warn";

const HUE: Record<StepTone, Hue> = {
  climb: "up",
  good: "good",
  warn1: "warn",
  warn2: "warn",
  bad: "warn",
};

/** One row of the rock plate's steps: from what charge to what charge,
 *  which setting (shares of the charge, 0..1). */
export interface StepRow {
  from: number;
  to: number;
  /** "100%", "min", "off". */
  value: string;
  /** "hold" for the window's setting. */
  word: string;
  tone: StepTone;
}

function valueOf(s: Setting): string {
  return s.kind === "pct" ? `${s.pct}%` : s.kind;
}

/** The steps as the plate lists them, up to the overcharge (the game draws
 *  that): a setting per row, the window's two halves one row when both are
 *  a percent (59 and 61: one setting to keep, the first). */
export function stepRows(steps: Step[], g: GuideView): StepRow[] {
  if (g.balance === null) return [];
  const out: StepRow[] = [];
  for (const s of steps) {
    if (s.tone === "bad") break;
    const set = settingOf(s.act);
    if (!set) continue;
    const prev = out.at(-1);
    const value = valueOf(set);
    if (prev && (prev.value === value || (s.half === "high" && set.kind === "pct" && prev.value.endsWith("%") && prev.tone === "good"))) {
      prev.to = s.to;
      continue;
    }
    out.push({ from: s.from, to: s.to, value, word: /^keep/i.test(s.act) ? "hold" : "", tone: s.tone });
  }
  return out;
}

/** The overcharge's start (1 when the guide finds none). */
export function overchargeAt(steps: Step[]): number {
  return steps.find((s) => s.tone === "bad")?.from ?? 1;
}

/** What changes next at `charge`: the next row's setting and where it
 *  starts, or the overcharge on the last row; `null` past it. */
export function nextChange(
  rows: StepRow[],
  over: number,
  charge: number,
): { value: string; at: number } | { overcharge: number } | null {
  const i = rows.findIndex((r) => charge < r.to);
  if (i < 0) return null;
  const next = rows[i + 1];
  return next ? { value: next.value, at: next.from } : { overcharge: over };
}

export interface Instruction {
  /** Up: above the readout, the triangle on top. Down: below it, the
   *  triangle underneath. Hold: above it, no triangle. */
  dir: "up" | "down" | "hold";
  value: string;
  /** "hold" under a held value. */
  word: string;
  hue: Hue;
}

/** What to do at `charge` with the throttle at `throttle` (percent; `null`
 *  while it doesn't read: the setting alone, no direction). */
export function instruction(
  steps: Step[],
  g: GuideView,
  charge: number,
  throttle: number | null,
): Instruction | null {
  if (g.balance === null) return { dir: "hold", value: "skip", word: "", hue: "warn" };
  const step = steps.find((s) => charge >= s.from && charge < s.to) ?? steps.at(-1);
  if (!step) return null;
  const set = step.tone === "bad" ? ({ kind: "off" } as const) : settingOf(step.act);
  if (!set) return null;
  if (set.kind === "off") return { dir: "down", value: "off", word: "", hue: "warn" };
  const value = set.kind === "pct" ? `${set.pct}%` : "min";
  const target = set.kind === "pct" ? set.pct : Math.round(g.throttleMinimum * 100);
  const hue = HUE[step.tone];
  if (throttle === null) return { dir: "hold", value, word: "", hue };
  if (Math.abs(throttle - target) <= 1) return { dir: "hold", value, word: "hold", hue: "good" };
  return { dir: throttle < target ? "up" : "down", value, word: "", hue: throttle < target ? "up" : "warn" };
}
