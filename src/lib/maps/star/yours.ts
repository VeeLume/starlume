// What there is for you, place by place: where your contracts go, what your
// plans want next, and what you have stored. The map glows there, its panel
// lists it, and the strip has the nearest of it.

import type { Entry, Mark, PlanStep } from "$lib/bindings";
import { isReady } from "$lib/modules/plans/model";
import { LAYER } from "./layers";
import { len, sub, type Vec } from "./vec";
import { gap, gm, isBody, shortName, type Atlas, type Node } from "./atlas";

export type Why = "contract" | "plan" | "items";

/** One thing to do at a place. */
export interface Errand {
  id: string;
  why: Why;
  node: Node;
  /** What it is. */
  name: string;
  /** What it is for. */
  small: string;
  value: string;
}

export const hueOf = (e: { why: Why }): string => LAYER[e.why].hue;
/** The line below its name: where it is, or what for where the name says it. */
export function under(e: Errand): string {
  const place = shortName(e.node);
  return (e.name.toLowerCase().includes(place.toLowerCase()) && e.small) || place;
}
const RANK: Record<Why, number> = { contract: 0, plan: 1, items: 2 };

// ── Contracts ───────────────────────────────────────────────────────────────

export interface Goal {
  mission: string;
  /** Its id; a filed session of an older version has none. */
  objective: string;
  title: string;
  text: string;
}
/** For one without an id: "Deliver 0/96 SCU" is still it when it is at 96. */
const same = (text: string) => text.replace(/\d+\/(\d+)/g, "$1").toLowerCase();

/** What the contracts you hold still ask for, by the session's log. */
export function goalsOf(timeline: Pick<Entry, "kind">[]): Goal[] {
  const titles = new Map<string, string>();
  /** Each with how often, where only its text tells them apart. */
  const open = new Map<string, Goal & { times: number }>();
  const drop = (mission: string) => {
    for (const [key, g] of open) if (g.mission === mission) open.delete(key);
  };
  for (const { kind: k } of timeline) {
    if (k.type === "mission_accepted" && k.mission_id) titles.set(k.mission_id, k.title);
    else if (k.type === "mission_ended") {
      if (k.mission_id) drop(k.mission_id);
    } else if (k.type === "objective" && k.mission_id) {
      const key = `${k.mission_id}|${k.objective_id ?? same(k.text)}`;
      const had = k.objective_id ? 0 : (open.get(key)?.times ?? 0);
      const times = had + (k.change === "New" ? 1 : -1);
      if (times > 0) open.set(key, { mission: k.mission_id, objective: k.objective_id ?? "", title: "", text: k.text, times });
      else open.delete(key);
    }
  }
  return [...open.values()].map(({ mission, objective, text }) => ({ mission, objective, text, title: titles.get(mission) ?? "" }));
}

/** Names as they are written in a sentence, the longest first. Several
 *  places of one name tell nothing. */
export function namesIn(atlas: Atlas): [string, Node][] {
  const by = new Map<string, Node | null>();
  for (const n of atlas.nodes.values()) {
    if (n.kind === "rock" || n.kind === "lagrange" || n.kind === "array") continue;
    for (const name of new Set([n.name, shortName(n)])) if (name.length > 3) by.set(name.toLowerCase(), by.has(name.toLowerCase()) ? null : n);
  }
  return [...by].flatMap(([name, n]): [string, Node][] => (n ? [[name, n]] : [])).sort((a, b) => b[0].length - a[0].length);
}
const letter = /[\p{L}\p{N}]/u;
/** The place a sentence names. */
export function placeIn(names: [string, Node][], text: string): Node | null {
  // "To Pyro System" is no place, and "Pyro I" is one.
  const t = text.toLowerCase();
  for (const [name, node] of names) {
    for (let i = t.indexOf(name); i >= 0; i = t.indexOf(name, i + 1)) {
      if (!letter.test(t[i - 1] ?? "") && !letter.test(t[i + name.length] ?? "")) return node;
    }
  }
  return null;
}
/** Up to this far from its middle is still the place, in Gm. */
const wide = (n: Node) => (n.kind === "city" ? 2e-5 : n.off ? 5e-6 : 1e-4);
/** The place where a mark is. One on a planet or moon counts in its turning
 *  frame, any other from the star: the size tells. */
export function placeAt(atlas: Atlas, mark: Vec): Node | null {
  const at = mark.map((v) => v / 1e9) as Vec;
  const star = len(at) > 1;
  let best: Node | null = null;
  let least = Infinity;
  for (const n of atlas.nodes.values()) {
    const p = star ? n.pos : isBody(n) ? null : n.off;
    if (!p || isBody(n) || n.kind === "marker") continue;
    const d = len(sub(p, at));
    if (d < least && d < wide(n)) [best, least] = [n, d];
  }
  return best;
}
/** By where the game marks it, else by the name in its text. Of what one
 *  contract asks for at one place, the first: the rest follows there. */
export function fromContracts(atlas: Atlas, names: [string, Node][], goals: Goal[], marks: Mark[]): Errand[] {
  const had = new Set<string>();
  return goals.flatMap((g) => {
    const mark = marks.filter((m) => g.objective && m.mission_id === g.mission && m.objective_id === g.objective);
    const node = mark.map((m) => placeAt(atlas, m.at)).find(Boolean) ?? placeIn(names, g.text);
    if (!node || had.has(`${g.mission}|${node.id}`)) return [];
    had.add(`${g.mission}|${node.id}`);
    return [{ id: `${g.mission}|${g.objective || g.text}`, why: "contract" as const, node, name: g.text, small: g.title, value: "" }];
  });
}

// ── Plans and what is stored ────────────────────────────────────────────────

/** What can be done now, at a place the map knows: not what is blocked or
 *  comes after another step that is still open. */
export function fromPlans(steps: PlanStep[], names: ReadonlyMap<string, string>, place: (site: string) => Node | null): Errand[] {
  const open = new Set(steps.map((s) => s.id));
  return steps.flatMap((s) => {
    const node = isReady(s, open) && s.at?.site ? place(s.at.site) : null;
    if (!node) return [];
    return [{ id: s.id, why: "plan" as const, node, name: s.title, small: names.get(s.plans[0]) ?? "", value: s.cost ? `${Math.round(s.cost).toLocaleString("en-US")} aUEC` : "" }];
  });
}

const many = (n: number, one: string) => `${n.toLocaleString("en-US")} ${one}${n === 1 ? "" : "s"}`;
export const heldText = (h: { items: number; ships: number }) => [h.items && many(h.items, "item"), h.ships && many(h.ships, "ship")].filter(Boolean).join(" and ");
export function fromStored(atlas: Atlas, held: ReadonlyMap<string, { items: number; ships: number }>): Errand[] {
  return [...held].flatMap(([id, h]) => {
    const node = atlas.nodes.get(id);
    return node ? [{ id: `held ${id}`, why: "items" as const, node, name: heldText(h), small: "Stored", value: "" }] : [];
  });
}

// ── Where to next ───────────────────────────────────────────────────────────

/** `undefined` where one is not known to be. */
export type Off = number | null | undefined;
export const awayFrom = (atlas: Atlas, from: Node | null, n: Node): Off => (from ? (from === n ? 0 : gap(atlas, from, n)) : undefined);
export const offText = (off: Off) => (off === undefined || off === null ? "" : off < 0.0005 ? "Here" : gm(off));
const inf = (off: Off) => off ?? Infinity;

/** At this place, at what is at this planet or moon, or in all of a system. */
export function around(atlas: Atlas, all: Errand[], system: string, n: Node | null): Errand[] {
  return all.filter((e) => {
    if (!n) return e.node.system === system;
    if (!isBody(n)) return e.node === n;
    for (let x: Node | null = e.node; x; x = (x.up && atlas.nodes.get(x.up)) || null) if (x === n) return true;
    return false;
  });
}
/** Contracts, then plans, then what is stored; the nearest first. */
export const sorted = (all: Errand[], off: (n: Node) => Off): Errand[] =>
  [...all].sort((a, b) => RANK[a.why] - RANK[b.why] || inf(off(a.node)) - inf(off(b.node)) || a.node.name.localeCompare(b.node.name) || a.name.localeCompare(b.name));

export interface NextStop {
  first: Errand;
  /** How much else there is to do. */
  more: number;
  /** What to look at: the place, or the body where it is at several of it. */
  show: Node;
  off: Off;
}
/** The nearest stops with something to do: what is at one planet or moon is
 *  one. What only lies there is no reason to fly. */
export function nextStops(atlas: Atlas, all: Errand[], off: (n: Node) => Off, most = 3): NextStop[] {
  const by = new Map<Node, Errand[]>();
  for (const e of sorted(all, off)) {
    if (e.why === "items") continue;
    const at = isBody(e.node) ? e.node : ((e.node.up && atlas.nodes.get(e.node.up)) || e.node);
    by.set(at, [...(by.get(at) ?? []), e]);
  }
  return [...by]
    .map(([at, [first, ...rest]]) => ({ first, more: rest.length, show: rest.some((e) => e.node !== first.node) ? at : first.node, off: off(first.node) }))
    .sort((a, b) => inf(a.off) - inf(b.off) || RANK[a.first.why] - RANK[b.first.why] || a.first.node.name.localeCompare(b.first.node.name))
    .slice(0, most);
}

/** What glows, by place: the most pressing of what is there. */
export function glowsOf(all: Errand[]): Map<string, Why> {
  const out = new Map<string, Why>();
  for (const e of all) {
    const was = out.get(e.node.id);
    if (!was || RANK[e.why] < RANK[was]) out.set(e.node.id, e.why);
  }
  return out;
}
