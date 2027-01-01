// Missions, for every page that shows them: names and texts as the game fills
// them in, the rank a mission asks for, the blueprints a run gives, and what a
// mission is to you with your rep and completed contracts. Contracts and
// Crafting read this (a module never imports another). Pure, over the cooked
// `MissionEntryView`.

import type { MissionEntryView, RepRequirementView, RepRowView } from "$lib/bindings";

/** A name the locale really has: some records ship a placeholder
 *  (`<= UNINITIALIZED =>`, `<= PLACEHOLDER =>`). */
export const realName = (t: string | null | undefined) => (t && t.trim() && !/PLACEHOLDER|UNINITIALIZED/.test(t) ? t : null);
/** The display name, falling back to the record's debug name. */
export const missionTitle = (m: MissionEntryView) => realName(m.title) ?? m.debug_name;

// ── Texts the game fills in ───────────────────────────────────────────────

/** A piece of a text; `slot`: the game puts a name there when it gives the
 *  mission (`[TargetName]`), shown as the word for what it stands for. */
export interface TextPart {
  text: string;
  slot: boolean;
}
const SLOTS: Record<string, string> = { "target name": "target", destination: "place", location: "place" };
function slotWord(raw: string): string {
  const w = raw
    .replace(/\|.*/, "")
    .replace(/ · /g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .trim();
  return SLOTS[w.toLowerCase()] ?? (/^(Pyro|Stanton|Nyx)/.test(w) ? w : w.toLowerCase());
}
export function textParts(t: string): TextPart[] {
  return t
    .split(/(\[[^\]\n]{1,60}\])/)
    .filter(Boolean)
    .map((p) => (/^\[.*\]$/.test(p) ? { text: slotWord(p.slice(1, -1)), slot: true } : { text: p, slot: false }));
}
/** The same as one string. */
export const plainText = (t: string) =>
  textParts(t)
    .map((p) => p.text)
    .join("");
/** Another mission by name, for a sentence; a few have none. */
export const nameOf = (title: string | null) => {
  const t = realName(title);
  return !t || t.trim() === "[title]" ? "a mission without a name" : plainText(t);
};
/** A mission's text without the rules drawn of dashes and the empty lines
 *  around them. The game's own marks stay, for `RichText`. */
export function briefing(t: string | null): string {
  return plainText((t ?? "").replace(/(\\r)?\\n/g, "\n"))
    .split("\n")
    .map((l) => l.replace(/^[-=_ ]{4,}|[-=_ ]{4,}$/g, ""))
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

/** Where a briefing says what it is about, as one paragraph: past the
 *  letterhead, the case number and the greeting, which are short lines. */
export function briefingStart(text: string): string {
  const lines = text.split("\n").map((l) => l.trim());
  const from = Math.max(0, lines.findIndex((l) => l.length >= 60));
  return lines.slice(from).filter(Boolean).join(" ").replace(/^Briefing: /, "");
}

export const factionOf = (m: MissionEntryView) => realName(m.faction?.name);

// ── Ranks ─────────────────────────────────────────────────────────────────

/**
 * The rank requirement with the mission's own faction, or the first one of a
 * mission that has no faction. A rank with somebody else is not its own.
 */
export function ownRequirement(m: MissionEntryView): RepRequirementView | null {
  const inclusive = m.rep_required.filter((r) => !r.exclude);
  const own = inclusive.filter((r) => r.faction != null && r.faction === m.faction?.name);
  // Several requirements on one faction must all hold: the window is their
  // intersection, so the strictest lower bound wins.
  const pick = (m.faction ? own : inclusive).toSorted((a, b) => (b.min_rank_index ?? 0) - (a.min_rank_index ?? 0));
  return pick[0] ?? null;
}

/** The ladder a requirement is measured on, and the window inside it. */
export interface Ladder {
  /** Rank names, lowest first. */
  ranks: string[];
  /** Reputation each rank begins at. */
  reps: number[];
  /** Each rank's standing GUID (what the reputation service reports). */
  ids: string[];
  /** Inclusive indices of the mission's window. */
  lo: number;
  hi: number;
  /** The window's lower rank in words when the ladder does not have it:
   *  `lo` is then no more than the bottom. */
  unplaced: string | null;
}

export function ladderOf(req: RepRequirementView): Ladder | null {
  if (req.ladder.length === 0) return null;
  const ranks = req.ladder.map((r, i) => r.name ?? `Rank ${i}`);
  const at = (name: string | null, index: number | null, fallback: number) => {
    // A placeholder names many ranks, so it finds none.
    const byName = realName(name) != null ? ranks.indexOf(name!) : -1;
    if (byName >= 0) return byName;
    if (index != null && index >= 0 && index < ranks.length) return index;
    return fallback;
  };
  const from = at(req.min_rank, req.min_rank_index, -1);
  const lo = Math.max(0, from);
  const unplaced = from >= 0 || req.min_rank == null ? null : realName(req.min_rank) ? `From ${req.min_rank}` : "Rank not named";
  const hi = Math.max(lo, at(req.max_rank, req.max_rank_index, ranks.length - 1));
  return { ranks, reps: req.ladder.map((r) => r.min_reputation), ids: req.ladder.map((r) => r.id), lo, hi, unplaced };
}

/** A few factions' ranks have no names in the game. */
export const namesRanks = (l: Ladder) => l.ranks.every((n) => realName(n));

/** Your rank by name: on a ladder that names only some of its ranks, the
 *  last named one you passed. */
export const rankName = (l: Ladder, i: number) => l.ranks.slice(0, i + 1).map(realName).findLast(Boolean) ?? null;

const repText = (n: number) => `${n.toLocaleString("en-US")} rep`;
/** A window's ends, by rep where the rank has no name. */
const fromText = (l: Ladder) => realName(l.ranks[l.lo]) ?? repText(l.reps[l.lo]);
const toText = (l: Ladder) => realName(l.ranks[l.hi]) ?? repText(l.reps[l.hi + 1] ?? l.reps[l.hi]);

/** The window in words: "From Jr. Contractor", "Neutral only". */
export function windowText(l: Ladder): string {
  if (l.unplaced) return l.unplaced;
  const top = l.hi === l.ranks.length - 1;
  if (l.lo === 0 && top) return "Any rank";
  if (l.lo === l.hi && realName(l.ranks[l.lo])) return `${l.ranks[l.lo]} only`;
  if (top) return `From ${fromText(l)}`;
  return l.lo === 0 ? `Up to ${toText(l)}` : `${fromText(l)} to ${toText(l)}`;
}

/**
 * A requirement's rank range in words, from its names alone (an excluded
 * faction's ladder may not be cooked): "Neutral or higher" when the range
 * reaches that faction's top, else "Neutral to Exalted".
 */
export function rangeText(r: RepRequirementView): string {
  const l = ladderOf(r);
  if (l && l.lo === 0 && l.hi === l.ranks.length - 1) return "any rank";
  if (l && l.hi === l.ranks.length - 1) return `${l.ranks[l.lo]} or higher`;
  if (r.min_rank && r.max_rank) return r.min_rank === r.max_rank ? r.min_rank : `${r.min_rank} to ${r.max_rank}`;
  return r.min_rank ? `${r.min_rank} or higher` : "any rank";
}

/** What a run pays: the fixed amount, else the calculated one. */
export const payOf = (m: MissionEntryView): number | null => m.payout.fixed ?? m.payout.estimate;

/** A pool's draw as the game runs it: a run that draws (at `chance`) gives
 *  one blueprint of the pool you do not own yet, so the pool is used up in
 *  `left` drawing runs, and every mission on the same pool gives the same. */
export type PoolDraw = { chance: number; left: number };

/** The draw from the mission's pool that holds blueprint `guid`: the
 *  blueprints in it you lack (`owns`; `guid` always counts). Of several
 *  pools holding it, the one used up soonest; null when none holds it. */
export function poolDraw(m: MissionEntryView, guid: string, owns: (g: string) => boolean = () => false): PoolDraw | null {
  let best: PoolDraw | null = null;
  for (const p of m.blueprint_rewards) {
    if (!p.blueprints.some((b) => b.blueprint_record_guid === guid)) continue;
    const left = p.blueprints.filter((b) => b.blueprint_record_guid === guid || !owns(b.blueprint_record_guid)).length;
    const d = { chance: Math.min(Math.max(p.chance, 0), 1), left };
    if (!best || (runsAll(d) ?? Infinity) < (runsAll(best) ?? Infinity)) best = d;
  }
  return best;
}

/** Runs until the pool has given all it holds for you (on average when a
 *  run may not draw); null when it never draws. */
export function runsAll(d: PoolDraw | null): number | null {
  if (!d || !(d.chance > 0) || d.left <= 0) return null;
  return Math.ceil(d.left / d.chance - 1e-9);
}

/** The chance one run gives blueprint `guid`: one of the pool's blueprints
 *  you lack, evenly. 0 when no pool holds it. */
export function blueprintChance(m: MissionEntryView, guid: string, owns?: (g: string) => boolean): number {
  const d = poolDraw(m, guid, owns);
  return d && d.left > 0 ? d.chance / d.left : 0;
}

/** "1 in 8" for a chance, rounded to the nearest whole "in". */
export function oddsText(chance: number): string {
  if (!(chance > 0)) return "—";
  if (chance >= 1) return "every run";
  return `1 in ${Math.round(1 / chance)}`;
}

// ── Your standing ─────────────────────────────────────────────────────────

/** Your reputation row for a requirement: same org, same ladder. */
export function rowFor(req: RepRequirementView, rows: RepRowView[]): RepRowView | null {
  if (!req.faction_geid) return null;
  return rows.find((r) => r.org_geid === req.faction_geid && (!req.scope || r.scope_id === req.scope)) ?? null;
}

/** Your score for a requirement. A reading lists only who you have rep with,
 *  so no row is 0 rep. */
export const scoreFor = (req: RepRequirementView, rows: RepRowView[]): Pick<RepRowView, "score" | "standing_id"> =>
  rowFor(req, rows) ?? { score: 0, standing_id: null };

/** Whether you stand in a requirement's window. An exclusion needs a row: no
 *  rep with a rival closes nothing. */
function inWindow(req: RepRequirementView, rows: RepRowView[]): boolean {
  const l = ladderOf(req);
  if (!l || (req.exclude && !rowFor(req, rows))) return false;
  const i = rankIndex(l, scoreFor(req, rows));
  return i >= l.lo && i <= l.hi;
}

/** Where a row sits on a ladder: by its score. The rank it was read with is
 *  only asked below the lowest rank: a patch moves where ranks begin, and the
 *  reading may be older than that. */
export function rankIndex(l: Ladder, row: Pick<RepRowView, "score" | "standing_id">): number {
  let at = -1;
  l.reps.forEach((min, i) => {
    if (row.score >= min) at = i;
  });
  return at >= 0 || !row.standing_id ? at : l.ids.indexOf(row.standing_id);
}

/**
 * What a mission is to you, given your rows and completed contracts:
 * - open: your rank fits and nothing else stands in the way;
 * - after: your rank fits, but other missions must be run first (a chain
 *   gate still shut);
 * - faction: it also needs a rank with another faction you lack;
 * - higher: your rank is below the window;
 * - closed: a faction rank you hold shuts it (an exclusion);
 * - outgrown: your rank is above the window;
 * - done: once only and already completed.
 */
export type Standing = "open" | "after" | "faction" | "higher" | "closed" | "outgrown" | "done";

export function standingOf(
  m: MissionEntryView,
  rows: RepRowView[],
  completed: Set<string>,
  tags: Map<string, number> = new Map(),
): Standing {
  if (m.once_only && m.contracts.some((c) => completed.has(c))) return "done";
  if (m.rep_required.some((r) => r.exclude && inWindow(r, rows))) return "closed";
  const own = ownRequirement(m);
  const l = own && ladderOf(own);
  if (l) {
    const i = rankIndex(l, scoreFor(own, rows));
    if (i < l.lo) return "higher";
    if (i > l.hi) return "outgrown";
  }
  const others = m.rep_required.filter((r) => !r.exclude && r.faction !== own?.faction);
  if (others.some((r) => !inWindow(r, rows))) return "faction";
  if (gatesLeft(m, completed, tags).length > 0) return "after";
  return "open";
}

type Gate = MissionEntryView["chain_gates"][number];

/** Where you are on one chain gate: the points you have toward it (the
 * wallet's counters for its tags, or the missions you completed where it
 * keeps none) and what is left. */
export function gateProgress(g: Gate, completed: Set<string>, tags: Map<string, number> = new Map()) {
  const counted = g.tags.reduce((n, t) => n + (tags.get(t.toLowerCase()) ?? 0), 0);
  const ways = g.missions.filter((c) => c.contracts.some((n) => completed.has(n))).length;
  const have = Math.max(counted, ways);
  return { gate: g, have, left: Math.max(0, g.need - have) };
}

/** The runs of one of a gate's missions that cover `left` points (a mission
 * with no known grant counts 1 a run). */
export function runsOf(left: number, way: { adds: number }): number {
  return Math.ceil(left / Math.max(1, way.adds));
}

/** Whether a gate counts tag points rather than runs: one of its missions
 * adds more than 1 a run (Alliance Aid), so each says its own runs. */
export function countsPoints(g: Gate): boolean {
  return g.missions.some((c) => c.adds > 1);
}

/** The chain gates still shut, in order. Every gate must open, each by its
 * points from any of its missions (each grants the tag it counts). */
export function gatesLeft(m: MissionEntryView, completed: Set<string>, tags: Map<string, number> = new Map()) {
  return m.chain_gates.map((g) => gateProgress(g, completed, tags)).filter((p) => p.left > 0);
}

/** What was read about you: your rep rows, the contracts you completed and
 *  the points you have toward chains. */
export interface You {
  rows: RepRowView[];
  completed: Set<string>;
  tags: Map<string, number>;
}

/** What stands between you and a mission, in a few words; "" when nothing. */
export function reasonText(standing: Standing | null, m: MissionEntryView, ladder: Ladder | null, you: You): string {
  switch (standing) {
    case "done":
      return "Done, once only";
    case "higher":
    case "outgrown":
      if (!ladder) return "";
      return standing === "higher" ? `From ${fromText(ladder)}` : `Up to ${toText(ladder)}`;
    case "closed": {
      const by = m.rep_required.find((r) => r.exclude && inWindow(r, you.rows));
      return `Closed by your ${by?.faction ?? "other"} standing`;
    }
    case "faction": {
      const own = ownRequirement(m);
      const other = m.rep_required.find((r) => !r.exclude && r.faction !== own?.faction && !inWindow(r, you.rows));
      return `Needs ${[other?.faction ?? "another faction", realName(other?.min_rank)].filter(Boolean).join(" ")}`;
    }
    case "after": {
      const [gate] = gatesLeft(m, you.completed, you.tags);
      if (!gate) return "";
      // The mission that takes the fewest runs leads.
      const [first, ...rest] = [...gate.gate.missions].sort((a, b) => runsOf(gate.left, a) - runsOf(gate.left, b));
      const n = first ? runsOf(gate.left, first) : gate.left;
      const runs = gate.gate.need === 1 ? "" : `${n} ${gate.have > 0 ? "more " : ""}run${n === 1 ? "" : "s"} of `;
      const others = rest.length === 0 ? "" : ` or ${rest.length === 1 ? "1 other" : `${rest.length} others`}`;
      return `After ${runs}${nameOf(first?.title ?? null)}${others}`;
    }
    default:
      return "";
  }
}
