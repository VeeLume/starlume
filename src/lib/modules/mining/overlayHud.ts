// What the overlay's mining layer draws at the game's mining HUD (decision
// 01a20dd2, board OverlayArc4): marks beside the CHARGE LEVEL arc where the
// throttle changes next, and the instruction at the LASER readout. Pure
// functions over the solve's steps (format.ts `steps`), the live charge and
// the live throttle (overlay_mining.rs).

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

export interface Mark {
  /** Charge share where it sits (the step's start). */
  at: number;
  label: string;
  hue: Hue;
}

function label(s: Setting): string {
  return s.kind === "pct" ? String(s.pct) : s.kind;
}

/** A mark at each charge where the setting changes: not at the start, not
 *  between the window's two halves (one step on the bar), not at the
 *  overcharge (the game draws it). */
export function marks(steps: Step[], g: GuideView): Mark[] {
  if (g.balance === null) return [];
  const out: Mark[] = [];
  let prev: string | null = null;
  for (const s of steps) {
    const set = settingOf(s.act);
    const l = set ? label(set) : null;
    if (s.from > 0 && s.half !== "high" && s.tone !== "bad" && l !== null && l !== prev)
      out.push({ at: s.from, label: l, hue: HUE[s.tone] });
    if (l !== null) prev = l;
  }
  return out;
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
