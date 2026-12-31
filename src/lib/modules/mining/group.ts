// Several ships on one rock. Beams that all fire make a light rock harder, not
// easier, so nobody has to: a rock counts by the best that any of the ships
// together do on it, the others hold fire. Each set of ships that fires is one
// solve of its own, shared by every group it is part of; here they are put
// together. Measuring them is Crew's part (groupMeasure.svelte.ts).

import type { ComfortView, EvalView, LaserInputView, LoadoutView } from "$lib/bindings";
import { plain, type Figures } from "./swaps";

/** Ships that fire together while the others hold fire: any of up to six (63
 *  sets). A bigger group is asked in threes or pairs, and as everyone at once. */
const fireTogether = (n: number) => (n <= 6 ? n : n <= 8 ? 3 : 2);

/** Every set of `n` ships worth measuring, as their places, the small first. */
export function firingSets(n: number): number[][] {
  const most = fireTogether(n);
  const out: number[][] = [];
  const add = (from: number, set: number[]) => {
    if (set.length) out.push(set);
    if (set.length === most) return;
    for (let i = from; i < n; i++) add(i + 1, [...set, i]);
  };
  add(0, []);
  if (n > most) out.push(Array.from({ length: n }, (_, i) => i));
  return out.sort((a, b) => a.length - b.length);
}

/** Some ships as one loadout: each its own ship, the first one leading. */
export function together(ships: LaserInputView[][]): LoadoutView {
  let after = 0;
  const lasers = ships.flatMap((ship) => {
    const base = Math.min(...ship.map((l) => l.owner));
    const own = plain(ship).map((l) => ({ ...l, owner: after + (l.owner - base) }));
    after = Math.max(after - 1, ...own.map((l) => l.owner)) + 1;
    return own;
  });
  return { lasers, gadget: null, lead: null };
}

// ── Every rock that spawns ──────────────────────────────────────────────────
// A solve samples the same rocks whoever flies, so its bars can be laid over
// each other: per bar, how many rocks crack cleanly and how many break at all.

const inOrder = (c: ComfortView[]) => [...c].sort((a, b) => (a.dist < b.dist ? -1 : a.dist > b.dist ? 1 : 0));
const sum = (l: number[]) => l.reduce((a, b) => a + b, 0);

/** A solve as two counts per bar, by distribution: small enough to keep a few
 *  hundred of them. */
export function cracksOf(comfort: ComfortView[]): Uint16Array {
  return Uint16Array.from(inOrder(comfort).flatMap((c) => c.bars.flatMap((b) => [b.counts[1] + b.counts[2], sum(b.counts) - b.counts[4]])));
}

/** A group on every rock, in the shape of a solve so the scores and the chart
 *  read it. `rocks`: any solve, for its rocks; `alone`: what your ship cracks
 *  by itself. The counts are: none, you alone, thanks to the others, breaks
 *  but not cleanly, can't break. */
export function groupComfort(rocks: ComfortView[], alone: Uint16Array, sets: Uint16Array[]): ComfortView[] {
  let i = 0;
  return inOrder(rocks).map(({ dist, bars }) => {
    const total = [0, 0, 0, 0, 0];
    const out = bars.map((b) => {
      const n = sum(b.counts);
      const good = Math.max(...sets.map((s) => s[i]));
      const breaks = Math.max(good, ...sets.map((s) => s[i + 1]));
      const mine = Math.min(alone[i], good);
      i += 2;
      const counts = [0, mine, good - mine, breaks - good, n - breaks];
      counts.forEach((x, k) => (total[k] += x));
      return { ...b, counts };
    });
    const n = sum(total) || 1;
    return { dist, bars: out, classes: { tooMuchPower: 0, easy: total[1] / n, manageable: total[2] / n, hard: total[3] / n, impossible: total[4] / n } };
  });
}

/** A group's chart, by the counts of [`groupComfort`]. */
export const GROUP_FILLS = [
  "transparent",
  "color-mix(in srgb, var(--success) 42%, transparent)",
  "color-mix(in srgb, var(--success) 92%, transparent)",
  "color-mix(in srgb, var(--text-dim) 48%, transparent)",
  "color-mix(in srgb, var(--text-dim) 22%, transparent)",
];

// ── One rock ────────────────────────────────────────────────────────────────

/** Which ships fire on the rock, and what it comes to. */
export interface Volley {
  set: number[];
  eval: EvalView;
}
export const cleanOf = (e: EvalView | null | undefined) => Math.round((e?.difficulty?.controlled ?? 0) * 100);

/** The best set of ships on the rock: the most clean cracks, by as few ships
 *  as do that; where nobody cracks it, the one that comes closest. Null when
 *  none could be measured. */
export function bestVolley(tried: { set: number[]; eval: EvalView | null }[]): Volley | null {
  let best: Volley | null = null;
  const better = (a: Volley, b: Volley) => {
    const clean = cleanOf(a.eval) - cleanOf(b.eval);
    if (clean) return clean > 0;
    const breaks = Number(!!a.eval.difficulty) - Number(!!b.eval.difficulty);
    if (breaks) return breaks > 0;
    return a.eval.difficulty ? a.set.length < b.set.length : a.eval.margin > b.eval.margin;
  };
  for (const { set, eval: e } of tried) {
    const x = e && { set, eval: e };
    if (x && (!best || better(x, best))) best = x;
  }
  return best;
}

// ── The best company ────────────────────────────────────────────────────────

export interface Mate {
  id: string;
  /** Who flies it: one person flies one ship. */
  owner: string;
}
export interface Company {
  ids: string[];
  to: Figures;
}

/** People a group is worth asking for. */
const LARGEST = 3;
/** The best groups another person is tried with: with five people that is
 *  every pair, with more it keeps the solves in bounds. */
const TRY_WITH = 4;
/** Points another person has to bring to be named. */
const WORTH = 2;

/** The best company of one, two and three people, each only when it is worth
 *  another person, and every group that is measured for it. A size is asked
 *  once the smaller one is known; `done` once nothing is left. */
export function bestCompany(mates: Mate[], alone: number, figures: (ids: string[]) => Figures | null | undefined): { best: Company[]; asked: string[][]; done: boolean } {
  const best: Company[] = [];
  const asked: string[][] = [];
  const known = new Map(mates.map((m) => [m.id, m]));
  let from: string[][] = [[]];
  let last = alone;
  for (let size = 1; size <= LARGEST; size++) {
    const groups = new Map<string, string[]>();
    for (const ids of from) {
      const owners = new Set(ids.map((id) => known.get(id)?.owner));
      for (const m of mates) {
        if (owners.has(m.owner)) continue;
        const group = mates.filter((x) => x.id === m.id || ids.includes(x.id)).map((x) => x.id);
        groups.set(group.join(), group);
      }
    }
    if (!groups.size) break;
    asked.push(...groups.values());
    const measured = [...groups.values()].map((ids) => ({ ids, to: figures(ids) }));
    if (measured.some((g) => g.to === undefined)) return { best, asked, done: false };
    const ranked = measured.filter((g): g is Company => !!g.to).sort((a, b) => b.to.main - a.to.main || b.to.second - a.to.second);
    if (ranked[0] && ranked[0].to.main - last >= WORTH) {
      best.push(ranked[0]);
      last = ranked[0].to.main;
    }
    from = ranked.slice(0, TRY_WITH).map((g) => g.ids);
  }
  return { best, asked, done: true };
}

/** "You", "You and Mika", "You, Ash and Mika"; a big group is counted. */
export function named(names: string[]): string {
  if (!names.length) return "You";
  if (names.length > 3) return `You and ${names.length} others`;
  return listing(["You", ...names]);
}
export const listing = (names: string[]) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`);
