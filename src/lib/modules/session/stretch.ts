// Session log: what many sessions add up to over a timeframe. Pure, like
// model.ts: vitest covers it.
//
// Everything here reads the history list only (`SessionSummary` with its
// digest), never a timeline, so a year costs one small file.
//
// Two rules hold it honest:
//   - one channel at a time: the PTU has its own wallet, and a line that
//     jumps between two balances says nothing;
//   - "than before" only when the time before was recorded whole
//     (`Stretch.before`): a history that starts halfway through it would
//     read as a rise.

import type { MoneyCause, SessionSummary } from "$lib/bindings";
import type { Reading } from "./GraphTip.svelte";
import { day as dateOf, dayTime } from "./model";

const HOUR = 3_600_000;
const MINUTE = 60_000;
const DAY = 24 * HOUR;

/** The timeframes the page offers, in days; `all` is the whole history. */
export type Span = "7" | "30" | "90" | "all";
export const SPANS: { value: Span; label: string }[] = [
  { value: "7", label: "7 days" },
  { value: "30", label: "30 days" },
  { value: "90", label: "90 days" },
  { value: "all", label: "All" },
];

/** How long a listed session ran. */
export function played(s: Pick<SessionSummary, "started_at" | "ended_at">, now: number): number {
  return Math.max(0, (s.ended_at ?? now) - s.started_at);
}

/** A game start that came to nothing: minutes long, no mission, no money.
 *  The lists fold these away. */
export function isShort(s: SessionSummary, now: number): boolean {
  return (
    played(s, now) < 15 * 60_000 &&
    s.missions_completed === 0 &&
    s.ships_destroyed === 0 &&
    s.digest.money.length === 0
  );
}

/** Local midnight of the day `at` falls on, `days` later. */
export function dayStart(at: number, days = 0): number {
  const d = new Date(at);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + days).getTime();
}

/** The channels played, the one played last first. */
export function channels(history: SessionSummary[]): string[] {
  return [...new Set(history.flatMap((s) => (s.channel ? [s.channel] : [])))];
}

/** The channel shown until one is picked: LIVE when it was ever played. */
export function defaultChannel(history: SessionSummary[]): string | null {
  const all = channels(history);
  return all.find((c) => c.toUpperCase() === "LIVE") ?? all[0] ?? null;
}

/** `channel`'s sessions. One whose channel is unknown is in every one. */
export function ofChannel(history: SessionSummary[], channel: string | null): SessionSummary[] {
  return channel ? history.filter((s) => !s.channel || s.channel === channel) : history;
}

/** Sums over some sessions. */
export interface Totals {
  sessions: number;
  /** Time played, in ms. */
  played: number;
  /** Of it, the time a balance was read: what a rate divides by. */
  tracked: number;
  missions: number;
  failed: number;
  abandoned: number;
  destroyed: number;
  lost: number;
  deaths: number;
  /** Income: every gain, with commodities as their profit. */
  earned: number;
  spent: number;
  /** `earned - spent`. */
  net: number;
}

/** One day (or week, or month) of a stretch. */
export interface Bucket extends Totals {
  from: number;
  to: number;
}

/** What one contract paid over a stretch. */
export interface ContractSum {
  key: string;
  /** The HUD's title, without the target in it; `null` = the log had none. */
  title: string | null;
  /** The record name, for a cleaned name when there is no title. */
  contract: string | null;
  completed: number;
  paid: number;
  /** Average minutes from accepting to completing; `null` = none timed. */
  minutes: number | null;
  /** Paid per minute spent on it (accept to done); `null` = none timed. */
  perMinute: number | null;
}

export interface ShipSum {
  className: string;
  ms: number;
  lost: number;
}

/** One cause's money: commodities as one signed figure, the rest as is. */
export interface FlowSum {
  cause: MoneyCause;
  net: number;
}

export interface Stretch {
  from: number;
  to: number;
  /** Newest first. */
  sessions: SessionSummary[];
  totals: Totals;
  /** The same length of time before; `null` when it was not recorded whole. */
  before: Totals | null;
  buckets: Bucket[];
  /** What a bucket is, for the axis and the hover line. */
  unit: "day" | "week" | "month";
  /** The balance over it, oldest first. */
  balance: { at: number; value: number }[];
  /** From the first reading of it to the last, so also what changed while
   *  nothing was recorded (`totals.net` is the sessions alone); `null` =
   *  never read. */
  risen: number | null;
  /** By what they paid, most first. */
  contracts: ContractSum[];
  /** By time, longest first. */
  ships: ShipSum[];
  /** Largest gain first, largest loss last. */
  flows: FlowSum[];
}

function none(): Totals {
  return {
    sessions: 0,
    played: 0,
    tracked: 0,
    missions: 0,
    failed: 0,
    abandoned: 0,
    destroyed: 0,
    lost: 0,
    deaths: 0,
    earned: 0,
    spent: 0,
    net: 0,
  };
}

function add(t: Totals, s: SessionSummary, now: number): void {
  const ms = played(s, now);
  t.sessions += 1;
  t.played += ms;
  if (s.opening_balance != null) t.tracked += ms;
  t.missions += s.missions_completed;
  t.failed += s.digest.missions_failed;
  t.abandoned += s.digest.missions_abandoned;
  t.destroyed += s.ships_destroyed;
  t.lost += s.ships_lost;
  t.deaths += s.digest.deaths;
  for (const f of s.digest.money) {
    // Cargo bought is not money spent: what counts is what the run made.
    const [gained, spent] = f.cause === "trade" ? [f.gained - f.spent, 0] : [f.gained, f.spent];
    t.earned += gained;
    t.spent += spent;
    t.net += gained - spent;
  }
}

export function totalsOf(sessions: SessionSummary[], now: number): Totals {
  const t = none();
  for (const s of sessions) add(t, s, now);
  return t;
}

/** Income per hour played, over the time a balance was read. Under a
 *  quarter of an hour of that says nothing. */
export function perHour(t: Totals): number | null {
  return t.tracked < HOUR / 4 ? null : t.earned / (t.tracked / HOUR);
}

/** A contract's title without what differs from run to run or tags it:
 *  "Cease and Desist - (Doffo Zahid)" → "Cease and Desist". */
export function plainTitle(title: string): string {
  const plain = title
    .replace(/\s*\[[^\]]*\]/g, "")
    .replace(/\s*-?\s*\([^)]*\)\s*$/, "")
    .trim();
  return plain || title;
}

function bucketsOf(
  sessions: SessionSummary[],
  from: number,
  to: number,
  now: number,
): Pick<Stretch, "buckets" | "unit"> {
  const days = Math.round((to - from) / DAY);
  const unit = days <= 100 ? "day" : days <= 730 ? "week" : "month";
  const buckets: Bucket[] = [];
  for (let at = from; at < to; ) {
    const d = new Date(at);
    const next =
      unit === "month"
        ? new Date(d.getFullYear(), d.getMonth() + 1, 1).getTime()
        : dayStart(at, unit === "week" ? 7 : 1);
    buckets.push({ ...none(), from: at, to: next });
    at = next;
  }
  for (const s of sessions) {
    const b = buckets.find((b) => s.started_at >= b.from && s.started_at < b.to);
    if (b) add(b, s, now);
  }
  return { buckets, unit };
}

/** The sessions of the last `span`, added up. Whole days: 7 days are today
 *  and the six before. `history` is one channel's, newest first. */
export function stretchOf(history: SessionSummary[], span: Span, now: number): Stretch {
  const to = dayStart(now, 1);
  const oldest = history.at(-1)?.started_at ?? now;
  const days = span === "all" ? null : Number(span);
  const from = days === null ? dayStart(oldest) : dayStart(now, 1 - days);
  const within = (a: number, b: number) =>
    history.filter((s) => s.started_at >= a && s.started_at < b);
  const sessions = within(from, to);

  let before: Totals | null = null;
  if (days !== null) {
    const start = dayStart(now, 1 - 2 * days);
    if (oldest < dayStart(start, 1)) before = totalsOf(within(start, from), now);
  }

  const balance: Stretch["balance"] = [];
  const contracts = new Map<string, ContractTime>();
  const ships = new Map<string, ShipSum>();
  const flows = new Map<MoneyCause, number>();
  for (const s of [...sessions].reverse()) {
    if (s.opening_balance != null) balance.push({ at: s.started_at, value: s.opening_balance });
    if (s.latest_balance != null) balance.push({ at: s.ended_at ?? now, value: s.latest_balance });
    for (const c of s.digest.contracts) {
      const key = c.contract ?? c.title ?? "";
      const sum = contracts.get(key) ?? {
        key,
        title: null,
        contract: c.contract,
        completed: 0,
        paid: 0,
        minutes: null,
        perMinute: null,
        timed: 0,
        ms: 0,
        timedPaid: 0,
      };
      sum.title ??= c.title ? plainTitle(c.title) : null;
      sum.completed += c.completed;
      sum.paid += c.paid;
      sum.timed += c.timed;
      sum.ms += c.timed_ms;
      sum.timedPaid += c.timed_paid;
      contracts.set(key, sum);
    }
    for (const ship of s.digest.ships) {
      const sum = ships.get(ship.class_name) ?? { className: ship.class_name, ms: 0, lost: 0 };
      sum.ms += ship.ms;
      sum.lost += ship.lost;
      ships.set(ship.class_name, sum);
    }
    for (const f of s.digest.money) {
      flows.set(f.cause, (flows.get(f.cause) ?? 0) + f.gained - f.spent);
    }
  }

  return {
    from,
    to,
    sessions,
    totals: totalsOf(sessions, now),
    before,
    ...bucketsOf(sessions, from, to, now),
    balance,
    risen: balance.length > 0 ? balance[balance.length - 1].value - balance[0].value : null,
    contracts: sameTitle([...contracts.values()])
      .map(({ timed, ms, timedPaid, ...c }) => ({
        ...c,
        minutes: timed > 0 ? ms / timed / 60_000 : null,
        perMinute: ms > 0 && timedPaid > 0 ? timedPaid / (ms / MINUTE) : null,
      }))
      .sort((a, b) => b.paid - a.paid || b.completed - a.completed),
    ships: [...ships.values()].sort((a, b) => b.ms - a.ms),
    flows: [...flows].map(([cause, net]) => ({ cause, net })).sort((a, b) => b.net - a.net),
  };
}

type ContractTime = ContractSum & { timed: number; ms: number; timedPaid: number };

/** The game has several records behind one title (a variant per place or
 *  target); the player took one contract, so they count as one. */
function sameTitle(list: ContractTime[]): ContractTime[] {
  const out = new Map<string, ContractTime>();
  for (const c of list) {
    const key = c.title ?? c.key;
    const sum = out.get(key);
    if (!sum) {
      out.set(key, { ...c });
      continue;
    }
    for (const of of ["completed", "paid", "timed", "ms", "timedPaid"] as const) sum[of] += c[of];
  }
  return [...out.values()];
}

/** The contracts by what they paid for the time on them, best first; those
 *  without a timed run have no place in it. */
export function byPay(contracts: ContractSum[]): (ContractSum & { perMinute: number })[] {
  return contracts
    .flatMap((c) => (c.perMinute === null ? [] : [{ ...c, perMinute: c.perMinute }]))
    .sort((a, b) => b.perMinute - a.perMinute);
}

/** What stands out in a stretch; `null` where nothing does. */
export interface Standouts {
  /** The session that made the most. */
  best: SessionSummary | null;
  longest: SessionSummary | null;
  /** The contract that paid the most in all. */
  contract: ContractSum | null;
  ship: ShipSum | null;
}

export function standouts(stretch: Stretch, now: number): Standouts {
  const top = <T>(list: T[], of: (t: T) => number): T | null =>
    list.reduce<T | null>((a, b) => (of(b) > (a ? of(a) : 0) ? b : a), null);
  return {
    best: top(stretch.sessions, (s) => s.net),
    longest: top(stretch.sessions, (s) => played(s, now)),
    contract: top(stretch.contracts, (c) => c.paid),
    ship: stretch.ships[0]?.ms ? stretch.ships[0] : null,
  };
}

/** "today", "yesterday", "13 days ago"; a date once that says more. */
export function daysAgo(at: number, now: number): string {
  // Rounded: a day is an hour longer or shorter when the clocks change.
  const days = Math.round((dayStart(now) - dayStart(at)) / DAY);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  return days <= 60 ? `${days} days ago` : dateOf(at);
}

/** One day of the session list. */
export interface DayGroup {
  /** Its midnight. */
  day: number;
  played: number;
  net: number;
  /** Newest first. */
  sessions: SessionSummary[];
  /** The starts that came to nothing ([`isShort`]). */
  short: SessionSummary[];
}

/** Sessions by the day they started on, newest first. */
export function byDay(sessions: SessionSummary[], now: number): DayGroup[] {
  const days = new Map<number, DayGroup>();
  for (const s of sessions) {
    const day = dayStart(s.started_at);
    const g = days.get(day) ?? { day, played: 0, net: 0, sessions: [], short: [] };
    g.played += played(s, now);
    g.net += s.net;
    (isShort(s, now) ? g.short : g.sessions).push(s);
    days.set(day, g);
  }
  return [...days.values()];
}

/** The average of each bucket and the ones just before it, `width` in all:
 *  the trend through a bar chart. `null` until there is something to average. */
export function trend(values: (number | null)[], width: number): (number | null)[] {
  return values.map((_, i) => {
    const near = values.slice(Math.max(0, i - width + 1), i + 1).filter((v) => v !== null);
    return near.length ? near.reduce((a, b) => a + b, 0) / near.length : null;
  });
}

// ── The balance as a line ───────────────────────────────────────────────────

const tenth = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });

/** "17.2M", "450K". Not `notation: "compact"`: German has no short thousand
 *  there and answers "353.143,8". */
export function compact(value: number): string {
  const size = Math.abs(value);
  if (size >= 999_500) return `${tenth.format(value / 1_000_000)}M`;
  if (size >= 1000) return `${Math.round(value / 1000)}K`;
  return String(Math.round(value));
}

/** "2 h", "45 min": a length at a glance, for a tile or an axis. */
export function hours(ms: number): string {
  const h = ms / HOUR;
  if (h < 1) return `${Math.round(ms / 60_000)} min`;
  return `${h < 10 ? Math.round(h * 10) / 10 : Math.round(h)} h`;
}

/** The balance as an SVG step path over `[from, to]`, filling the box, and
 *  the values at its top and bottom. `null` without a balance. */
export function balanceLine(
  points: { at: number; value: number }[],
  from: number,
  to: number,
  width: number,
  height: number,
): { line: string; area: string; end: { x: number; y: number }; min: number; max: number } | null {
  if (points.length === 0) return null;
  const values = points.map((p) => p.value);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const x = (at: number) =>
    +(Math.min(1, Math.max(0, (at - from) / (to - from))) * width).toFixed(1);
  const y = (v: number) => +(max === min ? height / 2 : ((max - v) / (max - min)) * height).toFixed(1);
  // Between two sessions the balance is known to stand still: straight
  // lines inside a session, level ones between.
  const line = points
    .map((p, i) => `${i === 0 ? `M0 ${y(p.value)} L` : "L"}${x(p.at)} ${y(p.value)}`)
    .join(" ");
  const last = points[points.length - 1];
  const end = { x: x(last.at), y: y(last.value) };
  return { line, area: `${line} V${height} H0 Z`, end, min, max };
}

/** The balance at a moment: the reading beside it when one is within
 *  `reach`, else the last one before it, which held until the next. Outside
 *  the readings it is the first or the last of them. */
export function readingAt(
  points: { at: number; value: number }[],
  at: number,
  reach = 0,
): { at: number; value: number; read: boolean } | null {
  if (points.length === 0) return null;
  const next = points.findIndex((p) => p.at >= at);
  if (next === 0) return { ...points[0], read: true };
  if (next === -1) return { ...points[points.length - 1], read: true };
  const [a, b] = [points[next - 1], points[next]];
  const near = at - a.at < b.at - at ? a : b;
  if (Math.abs(near.at - at) <= reach) return { ...near, read: true };
  return { at, value: a.value, read: false };
}

/** How far the tip reaches for a reading, as a share of the width. */
const TIP_REACH = 0.015;

/** The same at a share of a drawing `balanceLine` made, for the tip on it. */
export function tipAt(
  points: { at: number; value: number }[],
  from: number,
  to: number,
  pos: number,
): Reading | null {
  const got = readingAt(points, from + pos * (to - from), TIP_REACH * (to - from));
  if (!got) return null;
  const values = points.map((p) => p.value);
  const [min, max] = [Math.min(...values), Math.max(...values)];
  // The dot stays on the line, which runs straight to the next reading.
  const next = points.find((p) => p.at > got.at);
  const last = points.findLast((p) => p.at <= got.at);
  const drawn =
    !got.read && next && last
      ? last.value + ((next.value - last.value) * (got.at - last.at)) / (next.at - last.at)
      : got.value;
  return {
    value: got.value,
    when: got.read ? dayTime(got.at) : dateOf(got.at),
    dot: {
      x: Math.min(1, Math.max(0, (got.at - from) / (to - from))),
      y: max === min ? 0.5 : (max - drawn) / (max - min),
    },
  };
}
