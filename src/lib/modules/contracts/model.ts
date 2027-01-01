// Contracts: what the page shows, as pure functions over the cooked
// `MissionEntryView` (frontend rule 1: the data lives in the catalog store;
// this only shapes it). The catalog has an entry per place, rank or pay of a
// mission; the page shows those as one mission with versions (`foldMissions`)
// and groups them by what they are to you (`groupMissions`). Design: Firefly
// note 'Contracts design direction', passes 3 and 6.

import type { MissionEntryView, RepRequirementView } from "$lib/bindings";
import {
  factionOf,
  ladderOf,
  missionTitle,
  namesRanks,
  ownRequirement,
  payOf,
  plainText,
  rankIndex,
  realName,
  reasonText,
  scoreFor,
  standingOf,
  type Ladder,
  type Standing,
  type You,
} from "$lib/missions";

export * from "$lib/missions";

/** A stretch of time: "35 min", "2.5 h". */
export const span = (min: number) => (min >= 90 ? `${Math.round(min / 6) / 10} h` : `${Math.max(1, Math.round(min))} min`);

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

// ── One mission, its versions ─────────────────────────────────────────────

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

/** What stands between you and a row's version, in a few words. */
export const reasonOf = (row: MissionRow, v: MissionVersion, you: You) => reasonText(row.standing, v.m, v.ladder, you);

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
  /** The kind of work most of them are. */
  work: string;
}

/** How full the bar of rank `i` is, 0 to 100: yours by how far you are toward
 *  the next. */
export function rankFill({ ladder, score, you }: Pick<FactionEntry, "ladder" | "score" | "you">, i: number): number {
  if (!ladder || score == null || i > you) return 0;
  const [lo, hi] = [ladder.reps[i], ladder.reps[i + 1]];
  if (i < you || hi == null || hi <= lo) return 100;
  return score <= lo ? 0 : Math.max(6, Math.min(100, ((score - lo) / (hi - lo)) * 100));
}

/** Kinds of work with how many rows each has, the most frequent first. */
export function worksOf(rows: MissionRow[]): { work: string; n: number }[] {
  const by = new Map<string, number>();
  for (const r of rows) by.set(r.work, (by.get(r.work) ?? 0) + 1);
  return [...by].map(([work, n]) => ({ work, n })).sort((a, b) => b.n - a.n || a.work.localeCompare(b.work));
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
      work: worksOf(list)[0].work,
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

/** Waves of ships on your side, by their records' names, and what you do with
 *  them. A name that only mentions them (`EscortReinforcementsWave01`,
 *  `DefendLocation_EnemyShips`) is an enemy's. */
const FRIENDS: [RegExp, string][] = [
  [/^(ship to defend|escort ship)/i, "to guard"],
  [/^(allies|friendly ships|support ships)/i, "with you"],
  [/^recipient ship/i, "to refuel"],
  [/^salvageable ship/i, "to salvage"],
];
const MAKERS =
  /^(Aegis|Anvil|Aopoa|Argo|Banu|C\.O\.|Consolidated Outland|Crusader|Drake|Esperia|Gatac|Greycat|Kruger|Mirai|MISC|Origin|RSI|Tumbril|Vanduul) /;
/** What a slot's ship can be, without the makers: "Scorpius, Scorpius Antares". */
const shipNames = (ships: string[]) => [...new Set(ships.map((n) => n.replace(MAKERS, "")))].join(", ") || "Any ship";

/** A record's name as words: `UEE_Navy`, `PeopleAlliance`. XenoThreat is
 *  written as one. */
const wordsOf = (name: string) => name.replaceAll("_", " ").replace(/([a-z])(?!Threat)([A-Z])/g, "$1 $2");

export interface ShipGroup {
  /** One of these. */
  name: string;
  min: number;
  max: number;
}
export interface Wave {
  min: number;
  max: number;
  groups: ShipGroup[];
}

/** What you meet: the waves against you in their order, the ships on your
 *  side, people by kind, and who sends them. */
export function meetingsOf(m: MissionEntryView) {
  const waves: Wave[] = [];
  const friends: (ShipGroup & { what: string })[] = [];
  const friend = (g: ShipGroup, what: string) => {
    const had = friends.find((f) => f.name === g.name && f.what === what);
    if (had) [had.min, had.max] = [had.min + g.min, had.max + g.max];
    else friends.push({ ...g, what });
  };
  const people = new Map<string, ShipGroup>();
  const from = new Set<string>();
  for (const w of m.encounters.flatMap((e) => e.waves)) {
    const groups = w.ships.map((s) => ({ name: shipNames(s.ships), min: s.count_min, max: Math.max(s.count_min, s.count_max) })).filter((g) => g.max > 0);
    const what = FRIENDS.find(([re]) => re.test(waveName(w.name)))?.[1];
    if (what) groups.forEach((g) => friend(g, what));
    else {
      if (groups.length) waves.push({ min: groups.reduce((n, g) => n + g.min, 0), max: groups.reduce((n, g) => n + g.max, 0), groups });
      for (const s of [...w.ships, ...w.spawns.filter((x) => !x.allied)]) s.factions.forEach((f) => from.add(wordsOf(f)));
    }
    for (const s of w.spawns) {
      const kinds = s.kinds.map((k) => k.replace(/^PU_/, "").replaceAll("_", " ")).join(", ") || "NPC";
      const name = kinds[0].toUpperCase() + kinds.slice(1);
      if (s.allied) {
        friend({ name, min: s.count_min, max: s.count_max }, "with you");
        continue;
      }
      const e = people.get(name) ?? { name, min: 0, max: 0 };
      people.set(name, { name, min: e.min + s.count_min, max: e.max + s.count_max });
    }
  }
  const sum = (list: { min: number; max: number }[]) => list.reduce((n, x) => ({ min: n.min + x.min, max: n.max + x.max }), { min: 0, max: 0 });
  return { waves, ships: sum(waves), friends, people: [...people.values()], onFoot: sum([...people.values()]), from: [...from] };
}

/** What there is to carry, the most first. The game lists some goods twice, by
 *  the same amount: they count once. A maximum of 0 is none given. */
export function cargoOf(m: MissionEntryView) {
  const by = new Map<string, { name: string; min: number; max: number }>();
  for (const c of m.cargo) {
    const name = c.commodity ?? "Something";
    const e = by.get(name);
    const max = Math.max(c.min_scu, c.max_scu);
    if (!e || max > e.max) by.set(name, { name, min: c.min_scu, max });
  }
  const goods = [...by.values()].sort((a, b) => b.max - a.max);
  return { goods, min: goods.reduce((n, g) => n + g.min, 0), max: goods.reduce((n, g) => n + g.max, 0) };
}

/** "3", or "1 to 3". */
export const rangeOf = ({ min, max }: { min: number; max: number }) =>
  min === max ? max.toLocaleString("en-US") : `${min.toLocaleString("en-US")} to ${max.toLocaleString("en-US")}`;
