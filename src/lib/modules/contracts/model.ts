// Contracts: what the page shows, as pure functions over the cooked
// `MissionEntryView` (frontend rule 1: the data lives in the catalog store;
// this only shapes it). The catalog has an entry per place, rank or pay of a
// mission; the page shows those as one mission with versions (`foldMissions`)
// and groups them by what they are to you (`groupMissions`). Design: Firefly
// note 'Contracts design direction', pass 3.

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
