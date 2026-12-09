// The mining layer's two plates as data (decision 01a21715, board
// OverlayPage): what the rock plate and the live plate show, built from the
// layer's reading and the player's choice of facts. The overlay window
// (OverlayHud) and the Overlay page's preview (OverlayPreview) draw the
// same parts from it.

import type { OverlayMiningPhase, OverlayMiningView, RangeAdviceView } from "$lib/bindings";
import { difficulty, int, oreName, secs, steps as stepsOf, TONE_HUE } from "./format";
import { type Instruction, nextChange, overchargeAt, type StepRow, stepRows } from "./overlayHud";

/** The plates' spots and widths on a 2560x1440 screen (the board's); the
 *  overlay scales them by the screen's height and centres them, as the
 *  game's HUD is. overlay.rs keeps the same area clear: LAYER_AREA_REF. */
export const REF = { w: 2560, h: 1440 };
export const SPOTS = {
  rock: { x: 2160, y: 470, w: 340 },
  // Left of the cargo list's ore names (they start at 1885) and under the
  // arc's foot: at 1712 the plate covered the names (playtest 2026-12-09).
  live: { x: 1682, y: 1004, w: 196 },
};

/** The facts a player can put on each plate, in plate order. */
export const ROCK_FACTS = [
  { id: "verdict", label: "Verdict" },
  { id: "mass", label: "Mass" },
  { id: "time", label: "Time to crack" },
  { id: "tries", label: "Simulated tries" },
  { id: "scu", label: "SCU" },
  { id: "composition", label: "Composition" },
  { id: "heaviest", label: "Heaviest you break" },
  { id: "steps", label: "Steps" },
] as const;
export const LIVE_FACTS = [
  { id: "charge", label: "Charge" },
  { id: "bar", label: "Step bar" },
  { id: "next", label: "Next change" },
] as const;

export interface Status {
  tone: "wait" | "warn" | "good";
  text: string;
  /** Right-aligned: "1 of 2", the time it was read. */
  aside: string;
}

export interface RockFacts {
  name: string;
  mass: string | null;
  verdict: { word: string; hue: string } | null;
  tiles: { value: string; label: string }[];
  tries: { runs: number; crack: number; over: number; slow: number } | null;
  composition: { name: string; pct: number; inert: boolean }[] | null;
  rows: StepRow[] | null;
  /** Why it can't be solved. */
  why: string | null;
}

export interface LivePlateData {
  todo: Instruction;
  /** 0..1, `null` while the arc isn't read. */
  charge: number | null;
  rows: StepRow[];
  over: number;
  /** The arc is lost: the last instruction, dimmed. */
  lost: boolean;
  show: { charge: boolean; bar: boolean; next: boolean };
}

const time = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

/** The rock plate's status line. */
export function statusOf(phase: OverlayMiningPhase): Status {
  switch (phase.kind) {
    case "look":
      return { tone: "wait", text: "Scan the rock", aside: "" };
    case "reading":
      return { tone: "wait", text: "Reading", aside: phase.agreed > 0 ? "1 of 2" : "" };
    case "unreadable":
      return { tone: "warn", text: "Can't read the scan", aside: "" };
    case "incomplete":
      return { tone: "warn", text: "Game's scan incomplete, scan again", aside: "" };
    case "shown":
      return { tone: "good", text: "Checked", aside: time(phase.at) };
  }
}

/** "COPPER (ORE)" as the app writes ores: "Copper". */
export function titleOre(raw: string): string {
  const n = oreName(raw);
  return n ? n.toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase()) : "";
}

/** Whether the rock can be broken with the loadout (the live plate shows
 *  only then). */
export function breaks(view: OverlayMiningView): boolean {
  const y = view.report?.yours;
  return !!y && y.guide.balance !== null && !!y.eval.difficulty;
}

/** Where the lasers lose their power, for a rock they are too strong for:
 *  backing off is how such a rock is cracked without an overcharge, and the
 *  throttle alone doesn't say it (playtest 2026-12-09). The band is the
 *  game's (full power up to its start, none from its end), not a distance
 *  the model picked. */
export function fadeTile(range: RangeAdviceView | null, tooMuchPower: boolean): { value: string; label: string } | null {
  if (!range || !tooMuchPower || range.zeroM <= range.fullM) return null;
  return { value: `${int(range.fullM)}–${int(range.zeroM)} m`, label: "back off, power fades" };
}

/** What the rock plate shows of `view`, the facts in `facts` only. In the
 *  HUD's extraction mode the piece is collected, not cracked: its name,
 *  mass and SCU, no verdict on breaking it and no laser steps (a fragment
 *  got "Too much power" and a plan, playtest 2026-12-09). */
export function rockFacts(view: OverlayMiningView, facts: ReadonlySet<string>, extraction = false): RockFacts {
  const r = view.reading;
  const report = view.report;
  const y = report?.yours ?? null;
  const e = y?.eval ?? null;
  const d = e?.difficulty ?? null;
  const can = breaks(view) && !extraction;
  const v = extraction ? { word: "Extract", tone: "good" as const } : y ? difficulty(y.eval, y.guide) : { word: "No laser", tone: "faint" as const };
  const tiles: RockFacts["tiles"] = [];
  if (e && report) {
    if (!can && !extraction) tiles.push({ value: int(Math.max(0, e.need - e.power)), label: "power short" });
    if (can && d && facts.has("time")) tiles.push({ value: secs(d.medianTimeS), label: "to crack" });
    const fade = can && y ? fadeTile(y.range, y.guide.tooMuchPower) : null;
    if (fade) tiles.push(fade);
    if (facts.has("scu")) tiles.push({ value: report.rock.scu.toFixed(1), label: "SCU" });
    if (!extraction && (facts.has("heaviest") || !can)) tiles.push({ value: `${int(e.margin * report.rock.mass)} t`, label: "heaviest you break" });
  }
  const share = (x: number) => (d ? Math.round(x * d.runs) : 0);
  return {
    name: titleOre(r.rockName ?? "") || "Unknown rock",
    mass: facts.has("mass") && r.mass !== null ? `${int(r.mass)} t` : null,
    verdict: facts.has("verdict") ? { word: v.word, hue: TONE_HUE[v.tone] } : null,
    tiles,
    tries:
      facts.has("tries") && d && can
        ? { runs: d.runs, crack: share(d.controlled), over: share(d.overcharged), slow: share(d.timedOut) }
        : null,
    composition: facts.has("composition")
      ? r.rows
          .filter((w) => w.percent !== null)
          .map((w) => ({
            name: w.inert ? "Inert" : titleOre(w.name ?? w.element ?? "") || "Unknown",
            pct: w.percent ?? 0,
            inert: w.inert,
          }))
      : null,
    rows: facts.has("steps") && y && can ? stepRows(stepsOf(y.guide), y.guide) : null,
    why: report ? null : view.error,
  };
}

/** The live plate's parts for `view`'s guide. */
export function liveParts(view: OverlayMiningView): { rows: StepRow[]; over: number } | null {
  const g = view.report?.yours?.guide;
  if (!g || !breaks(view)) return null;
  const s = stepsOf(g);
  return { rows: stepRows(s, g), over: overchargeAt(s) };
}

export { nextChange };

/** The Overlay page's example: the Golem's 13,481 t copper rock of
 *  2026-10-17 03:51, solved with its loadout (Pitman, Focus III,
 *  Rieger-C3), the charge at 41 %. */
export const EXAMPLE = {
  status: { tone: "good", text: "Checked", aside: "14:32" } as Status,
  rock: (facts: ReadonlySet<string>): RockFacts => ({
    name: "Copper",
    mass: facts.has("mass") ? "13,481 t" : null,
    verdict: facts.has("verdict") ? { word: "Easy", hue: TONE_HUE.good } : null,
    tiles: [
      ...(facts.has("time") ? [{ value: "~48 s", label: "to crack" }] : []),
      ...(facts.has("scu") ? [{ value: "13.9", label: "SCU" }] : []),
      ...(facts.has("heaviest") ? [{ value: "23,156 t", label: "heaviest you break" }] : []),
    ],
    tries: facts.has("tries") ? { runs: 100, crack: 100, over: 0, slow: 0 } : null,
    composition: facts.has("composition")
      ? [
          { name: "Copper", pct: 57.39, inert: false },
          { name: "Copper", pct: 10.22, inert: false },
          { name: "Tin", pct: 8.92, inert: false },
          { name: "Inert", pct: 23.45, inert: true },
        ]
      : null,
    rows: facts.has("steps") ? EXAMPLE_ROWS : null,
    why: null,
  }),
  charge: 0.41,
  todo: { dir: "up", value: "100%", word: "", hue: "up" } as Instruction,
};

const EXAMPLE_ROWS: StepRow[] = [
  { from: 0, to: 0.45, value: "100%", word: "", tone: "climb" },
  { from: 0.45, to: 0.48, value: "95%", word: "", tone: "climb" },
  { from: 0.48, to: 0.67, value: "59%", word: "hold", tone: "good" },
  { from: 0.67, to: 0.79, value: "min", word: "", tone: "warn1" },
  { from: 0.79, to: 0.95, value: "off", word: "", tone: "warn2" },
];
export const EXAMPLE_OVER = 0.95;
export { EXAMPLE_ROWS };
