// The rock and the laser over the game as data (decision 01a21715): what each
// shows, built from the layer's reading and the player's choice of facts.

import type { EvalView, OverlayMiningPhase, OverlayMiningView, RangeAdviceView } from "$lib/bindings";
import { difficulty, int, steps as stepsOf, type Tone } from "./format";
import { type Instruction, nextChange, overchargeAt, type StepRow, stepRows } from "./overlayHud";
import { oreHue, oreName } from "$lib/ores";

/** One of the ladder's words or numbers, by the charge it stands at (0..1). */
export interface Ladder {
  steps: { from: number; to: number; tone: StepRow["tone"] | "bad" }[];
  labels: { at: number; text: string; good: boolean }[];
  marks: number[];
}

export interface RockShown {
  name: string;
  /** The ore's colour. */
  hue: string;
  mass: string;
  time: string;
  verdict: { word: string; hue: string } | null;
  /** It cannot be cracked, and what is missing. */
  no: { word: string; say: string } | null;
  /** The lasers are too strong: from where their power fades. */
  back: string | null;
  ladder: Ladder | null;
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

/** What the overlay waits for, in the rock's place. */
export function waitOf(phase: OverlayMiningPhase): string {
  switch (phase.kind) {
    case "look":
      return "Scan a rock";
    case "unreadable":
      return "Can't read the scan";
    case "incomplete":
      return "The game's scan is incomplete, scan again";
    default:
      return "Reading the scan";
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

/** The verdict in the colour that reads on the game. */
const TONES: Record<Tone, string> = {
  good: "var(--success-text)",
  warn: "var(--warning-text)",
  bad: "var(--destructive-text)",
  faint: "var(--muted-foreground)",
  power: "var(--hue-apricot-text)",
};

/** Where the lasers lose their power, for a rock they are too strong for:
 *  backing off is how such a rock is cracked without an overcharge, and the
 *  throttle alone doesn't say it (playtest 2026-12-09). The band is the
 *  game's (full power up to its start, none from its end), not a distance
 *  the model picked. */
export function backOff(range: RangeAdviceView | null, tooMuchPower: boolean): string | null {
  if (!range || !tooMuchPower || range.zeroM <= range.fullM) return null;
  return `Back off, power fades at ${int(range.fullM)} to ${int(range.zeroM)} m`;
}

/** What is missing to crack it. */
export function shortOf(e: Pick<EvalView, "need" | "power">): string {
  const times = e.power > 0 ? e.need / e.power : 0;
  if (times < 1) return "";
  return times < 1.05 ? "Just short of the power" : `Needs ${times.toFixed(1)} times your power`;
}

/** A setting as a word: "59%", "Minimum" (or "Min"), "Off". */
export const settingWord = (value: string, long = false): string =>
  value === "min" ? (long ? "Minimum" : "Min") : value === "off" ? "Off" : value;

/** Words nearer to each other than this share of the ladder would touch, and
 *  so would its numbers. */
const WORDS_APART = 0.12;
const MARKS_APART = 0.1;

/** The steps as a ladder by charge. A step too thin for its word goes without:
 *  the window's comes first, then the longest. */
export function ladderOf(rows: StepRow[], over: number): Ladder {
  const words = rows
    .map((r) => {
      const good = r.tone === "good";
      const set = settingWord(r.value, true);
      return { at: (r.from + r.to) / 2, text: r.word ? `${r.word[0].toUpperCase()}${r.word.slice(1)} ${set}` : set, good, long: r.to - r.from };
    })
    .sort((a, b) => Number(b.good) - Number(a.good) || b.long - a.long);
  const labels: Ladder["labels"] = [];
  for (const { long, ...w } of words) if (w.good || long > 0.06) if (labels.every((l) => Math.abs(l.at - w.at) >= WORDS_APART)) labels.push(w);
  // The window's two ends come first.
  const ends = rows.filter((r) => r.tone === "good").flatMap((r) => [r.from, r.to]);
  const marks: number[] = [];
  for (const m of [...ends, ...rows.map((r) => r.to)]) if (m > 0 && m < 1 && marks.every((x) => Math.abs(x - m) >= MARKS_APART)) marks.push(m);
  return {
    steps: [...rows.map(({ from, to, tone }) => ({ from, to, tone })), ...(over < 1 ? [{ from: over, to: 1, tone: "bad" as const }] : [])],
    labels: labels.sort((a, b) => a.at - b.at),
    marks: marks.sort((a, b) => a - b),
  };
}

/** What the overlay shows of `view`, the facts in `facts` only. In the HUD's
 *  extraction mode the piece is collected, not cracked: its name and mass, no
 *  verdict on breaking it and no laser steps (a fragment got "Too much power"
 *  and a plan, playtest 2026-12-09). */
export function rockOf(view: OverlayMiningView, facts: ReadonlySet<string>, extraction = false): RockShown {
  const r = view.reading;
  const y = view.report?.yours ?? null;
  const can = breaks(view) && !extraction;
  const v = extraction ? { word: "Extract", tone: "good" as const } : y ? difficulty(y.eval, y.guide) : { word: "No laser", tone: "faint" as const };
  const no = !!y && !can && !extraction;
  const median = y?.eval.difficulty?.medianTimeS ?? null;
  const name = titleOre(r.rockName ?? "");
  const rows = y && can && facts.has("steps") ? stepRows(stepsOf(y.guide), y.guide) : [];
  return {
    name: name || "Unknown rock",
    hue: oreHue(name),
    mass: r.mass === null ? "" : `${int(r.mass)} t`,
    time: can && median !== null && facts.has("time") ? `${Math.round(median)} s to crack` : "",
    verdict: facts.has("verdict") && !no ? { word: v.word, hue: TONES[v.tone] } : null,
    no: no && y ? { word: "Can't break it", say: shortOf(y.eval) } : null,
    back: can && y ? backOff(y.range, y.guide.tooMuchPower) : null,
    ladder: rows.length && y ? ladderOf(rows, overchargeAt(stepsOf(y.guide))) : null,
    why: view.report ? null : view.error,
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
  rock: (facts: ReadonlySet<string>): RockShown => ({
    name: "Copper",
    hue: oreHue("Copper"),
    mass: "13,481 t",
    time: facts.has("time") ? "48 s to crack" : "",
    verdict: facts.has("verdict") ? { word: "Easy", hue: TONES.good } : null,
    no: null,
    back: null,
    ladder: facts.has("steps") ? ladderOf(EXAMPLE_ROWS, EXAMPLE_OVER) : null,
    why: null,
  }),
  live: (facts: readonly string[]): LivePlateData => ({
    todo: { dir: "up", value: "100%", word: "", hue: "up" },
    charge: 0.41,
    rows: EXAMPLE_ROWS,
    over: EXAMPLE_OVER,
    lost: false,
    show: { charge: facts.includes("charge"), bar: facts.includes("bar"), next: facts.includes("next") },
  }),
};

const EXAMPLE_ROWS: StepRow[] = [
  { from: 0, to: 0.45, value: "100%", word: "", tone: "climb" },
  { from: 0.45, to: 0.48, value: "95%", word: "", tone: "climb" },
  { from: 0.48, to: 0.67, value: "59%", word: "hold", tone: "good" },
  { from: 0.67, to: 0.79, value: "min", word: "", tone: "warn1" },
  { from: 0.79, to: 0.95, value: "off", word: "", tone: "warn2" },
];
const EXAMPLE_OVER = 0.95;
