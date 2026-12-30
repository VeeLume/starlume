// Contracts: what the page shows, as pure functions over the cooked
// `MissionEntryView` (frontend rule 1: the data lives in the catalog store;
// this only shapes it). The catalog has an entry per place, rank or pay of a
// mission; the page shows those as one mission with versions (`foldMissions`)
// and groups them by what they are to you (`groupMissions`). Design: Firefly
// note 'Contracts design direction', pass 3.

import type { MissionEntryView, RepRequirementView, RepRowView } from "$lib/bindings";

/** A name the locale really has: some records ship a placeholder
 *  (`<= UNINITIALIZED =>`, `<= PLACEHOLDER =>`). */
const realName = (t: string | null | undefined) => (t && t.trim() && !/PLACEHOLDER|UNINITIALIZED/.test(t) ? t : null);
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

/** A stretch of time: "35 min", "2.5 h". */
export const span = (min: number) => (min >= 90 ? `${Math.round(min / 6) / 10} h` : `${Math.max(1, Math.round(min))} min`);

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

/** Rep one run gives with the mission's own faction, null when it gives none
 *  or the game works it out. */
export function ownRep(m: MissionEntryView): number | null {
  return (m.reputation.find((r) => r.faction_guid === m.faction?.guid) ?? m.reputation[0])?.amount ?? null;
}

/** Your average over the runs the Session Log measured (`yours`, minutes by
 *  contract record name), else the game's time budget. */
export function minutesOf(m: MissionEntryView, yours?: Partial<Record<string, number>> | null): { min: number; yours: boolean } | null {
  const mine = m.contracts.map((c) => yours?.[c]).filter((x): x is number => x != null && x > 0);
  if (mine.length > 0) return { min: mine.reduce((a, b) => a + b, 0) / mine.length, yours: true };
  return m.payout.time_to_complete > 0 ? { min: m.payout.time_to_complete, yours: false } : null;
}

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

/** The blueprint's display name, from any pool that lists it. */
export function blueprintName(ms: MissionEntryView[], guid: string): string | null {
  for (const m of ms)
    for (const p of m.blueprint_rewards)
      for (const b of p.blueprints) if (b.blueprint_record_guid === guid) return b.name ?? null;
  return null;
}

/** The ladder most of them are measured on. */
function commonLadder(ladders: Ladder[]): Ladder | null {
  const counts = new Map<string, { ladder: Ladder; n: number }>();
  for (const ladder of ladders) {
    const key = ladder.ranks.join("\u0000");
    const e = counts.get(key) ?? { ladder, n: 0 };
    e.n += 1;
    counts.set(key, e);
  }
  return [...counts.values()].sort((a, b) => b.n - a.n)[0]?.ladder ?? null;
}

// ── Your standing ─────────────────────────────────────────────────────────

/** Your reputation row for a requirement: same org, same ladder. */
export function rowFor(req: RepRequirementView, rows: RepRowView[]): RepRowView | null {
  if (!req.faction_geid) return null;
  return rows.find((r) => r.org_geid === req.faction_geid && (!req.scope || r.scope_id === req.scope)) ?? null;
}

/** Your score for a requirement. A reading lists only who you have rep with,
 *  so no row is 0 rep. */
const scoreFor = (req: RepRequirementView, rows: RepRowView[]): Pick<RepRowView, "score" | "standing_id"> =>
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

// ── One mission, its versions ─────────────────────────────────────────────

/** What was read about you: your rep rows, the contracts you completed and
 *  the points you have toward chains. */
export interface You {
  rows: RepRowView[];
  completed: Set<string>;
  tags: Map<string, number>;
}

/** One way a mission is offered: a place, a rank, a pay. */
export interface MissionVersion {
  id: string;
  /** Every catalog entry that is the same in all the page shows. */
  ids: string[];
  /** Its contracts are those of all of them. */
  m: MissionEntryView;
  ladder: Ladder | null;
}

/** A row of the list. */
export interface MissionRow {
  /** The first version's id. */
  key: string;
  title: string;
  /** It has a title, not only a record name. */
  named: boolean;
  faction: string | null;
  work: string;
  /** What it is to you; null until your standing is read. */
  standing: Standing | null;
  /** Gives points for an event, so it is offered only while that runs. */
  event: boolean;
  /** Best pay first. */
  versions: MissionVersion[];
  /** The lowest rank a version starts at. */
  lo: number;
  /** The best of its versions. */
  pay: number;
  rep: number;
  systems: Set<string>;
  regions: Set<string>;
  blueprints: Set<string>;
  /** What the search looks in. */
  text: string;
}

/** The kind of work: the three kinds of hauling are one, and two categories
 *  the game never meant to show are "Other". */
export function workOf(m: MissionEntryView): string {
  const c = m.category?.name;
  if (!c || c === "local" || c === "Battaglia") return "Other";
  return c.startsWith("Hauling") ? "Hauling" : c;
}
export const factionOf = (m: MissionEntryView) => realName(m.faction?.name);
export const regionKey = (system: string, name: string) => (name && name !== system ? `${name}, ${system}` : system);

/** Everything the page shows of an entry, as one string. */
const shown = (m: MissionEntryView, l: Ladder | null) =>
  JSON.stringify([
    m.description,
    m.payout,
    m.reputation,
    m.locations,
    m.blueprint_rewards.map((p) => [p.chance, p.blueprints.map((b) => b.blueprint_record_guid).sort()]),
    m.encounters,
    m.illegal,
    m.shareable,
    m.once_only,
    m.cooldown_seconds,
    m.item_rewards,
    m.scrip,
    m.cargo,
    l && [l.lo, l.hi, l.ranks],
    m.rep_required.map((r) => [r.faction, r.exclude, r.min_rank, r.max_rank]),
    m.chain_gates.map((g) => [g.need, g.missions.map((c) => c.mission_id)]),
  ]);

/** The catalog as the page lists it: entries with one title, faction, kind of
 *  work and the same thing in your way are versions of one mission. */
export function foldMissions(ms: MissionEntryView[], you: You | null): MissionRow[] {
  const by = new Map<string, { m: MissionEntryView; standing: Standing | null }[]>();
  for (const m of ms) {
    const standing = you && standingOf(m, you.rows, you.completed, you.tags);
    const key = [missionTitle(m).trim(), factionOf(m), m.category?.name, standing, m.event_rewards.length > 0].join("\u0000");
    const list = by.get(key);
    if (list) list.push({ m, standing });
    else by.set(key, [{ m, standing }]);
  }
  return [...by.values()].map((entries) => {
    const same = new Map<string, MissionVersion>();
    for (const { m } of entries) {
      const own = ownRequirement(m);
      const ladder = own ? ladderOf(own) : null;
      const key = entries.length > 1 ? shown(m, ladder) : "";
      const twin = same.get(key);
      if (twin) {
        twin.ids.push(m.mission_id);
        twin.m = { ...twin.m, contracts: [...twin.m.contracts, ...m.contracts] };
      } else same.set(key, { id: m.mission_id, ids: [m.mission_id], m, ladder });
    }
    const versions = [...same.values()].sort((a, b) => (payOf(b.m) ?? 0) - (payOf(a.m) ?? 0));
    const [{ m, standing }] = entries;
    const all = versions.map((v) => v.m);
    const faction = factionOf(m);
    const regions = new Set(all.flatMap((x) => x.locations.map((l) => regionKey(l.system, l.name))));
    const pools = all.flatMap((x) => x.blueprint_rewards.flatMap((p) => p.blueprints));
    const title = missionTitle(m)
      .replace(/<\/?EM\d>/g, "")
      .replace(/\\n|\n/g, " ")
      .trim();
    return {
      key: versions[0].id,
      title,
      named: !!realName(m.title),
      faction,
      work: workOf(m),
      standing,
      event: m.event_rewards.length > 0,
      versions,
      lo: Math.min(...versions.map((v) => v.ladder?.lo ?? 0)),
      pay: Math.max(...all.map((x) => payOf(x) ?? 0)),
      rep: Math.max(...all.map((x) => ownRep(x) ?? 0)),
      systems: new Set(all.flatMap((x) => x.locations.map((l) => l.system))),
      regions,
      blueprints: new Set(pools.map((b) => b.blueprint_record_guid)),
      text: [title, plainText(title), faction, workOf(m), m.category?.name, ...regions, ...new Set(pools.map((b) => b.name))]
        .join(" ")
        .toLowerCase(),
    };
  });
}

/** Where versions are offered, in a few words; "" when the data has no place. */
export function whereText(versions: MissionVersion[]): string {
  const regions = new Map(versions.flatMap((v) => v.m.locations.map((l) => [regionKey(l.system, l.name), l.system] as const)));
  if (regions.size === 0) return "";
  if (regions.size === 1) return [...regions.keys()][0];
  const systems = [...new Set(regions.values())].sort();
  return systems.length === 1 ? `${regions.size} regions in ${systems[0]}` : systems.join(", ");
}

/** What stands between you and a mission, in a few words; "" when nothing. */
export function reasonOf(row: MissionRow, v: MissionVersion, you: You): string {
  const { m, ladder } = v;
  switch (row.standing) {
    case "done":
      return "Done, once only";
    case "higher":
    case "outgrown":
      if (!ladder) return "";
      return row.standing === "higher" ? `From ${fromText(ladder)}` : `Up to ${toText(ladder)}`;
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

// ── The factions ──────────────────────────────────────────────────────────

export interface FactionEntry {
  name: string;
  geid: string | null;
  /** The ladder's reputation scope GUID (with the GEID, how a rank is planned). */
  scope: string | null;
  ladder: Ladder | null;
  /** Your rank on the ladder, -1 while your ranks are not read. */
  you: number;
  /** Your rep, 0 where the reading has none; null while there is no reading. */
  score: number | null;
  missions: number;
  /** Those you can take now. */
  open: number;
  /** Per rank, how many start there. */
  perRank: number[];
}

/** Every faction that gives missions, those you have rep with first, then
 *  by how many it has. Event missions count for no faction. */
export function factionsOf(rows: MissionRow[], you: You | null): FactionEntry[] {
  const by = new Map<string, MissionRow[]>();
  for (const r of rows) {
    if (!r.faction || r.event) continue;
    const list = by.get(r.faction);
    if (list) list.push(r);
    else by.set(r.faction, [r]);
  }
  const out = [...by].map(([name, list]): FactionEntry => {
    const reqs = list
      .flatMap((r) => r.versions.map((v) => ownRequirement(v.m)))
      .filter((r): r is RepRequirementView => r?.faction === name && r.ladder.length > 0);
    const ladder = commonLadder(reqs.map((r) => ladderOf(r)!));
    const sample = ladder && reqs.find((r) => ladderOf(r)!.ranks.join() === ladder.ranks.join());
    const row = you && (sample ? scoreFor(sample, you.rows) : { score: 0, standing_id: null });
    const perRank = (ladder?.ranks ?? []).map(() => 0);
    for (const r of list) if (r.lo < perRank.length) perRank[r.lo] += 1;
    return {
      name,
      geid: sample?.faction_geid ?? null,
      scope: sample?.scope ?? null,
      ladder,
      you: ladder && row ? rankIndex(ladder, row) : -1,
      score: row?.score ?? null,
      missions: list.length,
      open: list.filter((r) => r.standing === "open").length,
      perRank,
    };
  });
  return out.sort((a, b) => Number(!!b.score) - Number(!!a.score) || b.missions - a.missions);
}

// ── The list ──────────────────────────────────────────────────────────────

export const SORTS = [
  { value: "pays", label: "Most aUEC" },
  { value: "paymin", label: "Most aUEC a minute" },
  { value: "rep", label: "Most rep" },
  { value: "repmin", label: "Most rep a minute" },
  { value: "time", label: "Shortest" },
  { value: "name", label: "Name" },
];

/** In the picked order. Records without a title come last in every one. */
export function sortMissions(rows: MissionRow[], sort: string, yours?: Partial<Record<string, number>> | null): MissionRow[] {
  const min = new Map(rows.map((r) => [r, minutesOf(r.versions[0].m, yours)?.min ?? Infinity]));
  const value: Record<string, (r: MissionRow) => number> = {
    pays: (r) => r.pay,
    paymin: (r) => r.pay / min.get(r)!,
    rep: (r) => r.rep,
    repmin: (r) => r.rep / min.get(r)!,
    time: (r) => (min.get(r) === Infinity ? -1e9 : -min.get(r)!),
  };
  const of = value[sort] ?? value.pays;
  const by =
    sort === "name"
      ? (a: MissionRow, b: MissionRow) => a.title.localeCompare(b.title)
      : (a: MissionRow, b: MissionRow) => of(b) - of(a) || b.pay - a.pay;
  return rows.toSorted((a, b) => Number(b.named) - Number(a.named) || by(a, b));
}

export interface MissionGroup {
  label: string;
  rows: MissionRow[];
}

const LOCKED: { id: Standing; label: string }[] = [
  { id: "after", label: "After another mission" },
  { id: "faction", label: "Needs another faction" },
  { id: "higher", label: "Higher rank" },
  { id: "closed", label: "Closed to you" },
  { id: "outgrown", label: "Below your rank" },
  { id: "done", label: "Done" },
];

/**
 * The rows under headings, each in the order it came in. With a faction, what
 * you can take stands by kind of work and what is ahead by the rank that opens
 * it; a picked rank shows what starts there, then what else is open at it.
 */
export function groupMissions(rows: MissionRow[], faction: FactionEntry | null, rank = -1): MissionGroup[] {
  const groups: MissionGroup[] = [];
  const put = (label: string, list: MissionRow[]) => {
    if (list.length) groups.push({ label, rows: list });
  };
  const ladder = faction?.ladder ?? null;
  if (ladder && rank >= 0) {
    const at = (r: MissionRow) => r.versions.some((v) => !v.ladder || (v.ladder.lo <= rank && v.ladder.hi >= rank));
    put(`From ${ladder.ranks[rank]}`, rows.filter((r) => r.lo === rank));
    put(`Also open at ${ladder.ranks[rank]}`, rows.filter((r) => r.lo < rank && at(r)));
    return groups;
  }
  const regular = rows.filter((r) => !r.event);
  // Before your standing is read, nothing is known to be in the way.
  const open = regular.filter((r) => r.standing === "open" || r.standing === null);
  if (faction) {
    const kinds = new Map<string, MissionRow[]>();
    for (const r of open) kinds.set(r.work, [...(kinds.get(r.work) ?? []), r]);
    for (const [work, list] of [...kinds].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0]))) put(work, list);
  } else put(open[0]?.standing === null ? "Missions" : "You can take", open);
  for (const { id, label } of LOCKED) {
    const list = regular.filter((r) => r.standing === id);
    if (id === "higher" && ladder && namesRanks(ladder)) {
      ladder.ranks.forEach((name, i) => put(`From ${name}`, list.filter((r) => r.lo === i)));
      put(label, list.filter((r) => r.lo >= ladder.ranks.length));
    } else put(label, list);
  }
  put("Only while an event runs", rows.filter((r) => r.event));
  return groups;
}

// ── What you meet ─────────────────────────────────────────────────────────

/** The record's name for a wave, in words: `ShipWave01Wrapper` -> "Ship wave 1". */
export function waveName(raw: string): string {
  const words = raw
    .replace(/Wrapper|_/g, " ")
    .replace(/([a-z])([A-Z0-9])/g, "$1 $2")
    .replace(/\b0+(\d)/g, "$1")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
  return words ? words[0].toUpperCase() + words.slice(1) : "Ships";
}

/** Ships, people by kind, and who sends them. Waves drawn from the same ships
 *  stand together, with how many come in one of them. */
export function meetingsOf(m: MissionEntryView) {
  const ships = new Map<string, { waves: string[]; min: number; max: number; ships: string[] }>();
  const people = new Map<string, { name: string; min: number; max: number }>();
  const from = new Set<string>();
  for (const w of m.encounters.flatMap((e) => e.waves)) {
    for (const s of w.ships) {
      const key = s.ships.join();
      const e = ships.get(key) ?? { waves: [], min: s.count_min, max: s.count_max, ships: s.ships };
      ships.set(key, { ...e, waves: [...e.waves, waveName(w.name)], min: Math.min(e.min, s.count_min), max: Math.max(e.max, s.count_max) });
      s.factions.forEach((f) => from.add(f));
    }
    for (const s of w.spawns) {
      const kinds = s.kinds.map((k) => k.replace(/^PU_/, "").replaceAll("_", " ")).join(", ") || "NPC";
      const name = kinds[0].toUpperCase() + kinds.slice(1);
      const e = people.get(name) ?? { name, min: 0, max: 0 };
      people.set(name, { name, min: e.min + s.count_min, max: e.max + s.count_max });
      s.factions.forEach((f) => from.add(f));
    }
  }
  return { ships: [...ships.values()], people: [...people.values()], from: [...from] };
}
