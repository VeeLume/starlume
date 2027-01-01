// The check-up: what on a ship is worth changing, for what one does with it,
// out of the parts one can get. Every part of a kind is measured by one figure
// of the ship; a swap is proposed when that figure gains enough. Pure; the
// figures come from the backend (`state/checkup.svelte.ts`).

import type { CandidateView, ShipPageView, SlotView, StatView } from "$lib/bindings";
import { damages, type Figures } from "./fight";
import { asked, held, placeOf, stat } from "./offer";

export type KindId = "pilot" | "turrets" | "shields" | "power" | "coolers" | "quantum";
export type PurposeId = "all" | "fighting" | "hauling" | "stealth" | "travel";
export const PURPOSES: { id: PurposeId; label: string; /** What is changed first. */ first: KindId[] }[] = [
  { id: "all", label: "All-round", first: ["pilot", "turrets"] },
  { id: "fighting", label: "Fighting", first: ["pilot", "turrets", "shields"] },
  { id: "hauling", label: "Hauling", first: ["shields", "quantum"] },
  { id: "stealth", label: "Stealth", first: ["coolers", "power"] },
  { id: "travel", label: "Travel", first: ["quantum"] },
];
export type FromId = "shops" | "held" | "craft" | "players";

/** Parts of one kind and size that are changed together. */
export interface Topic {
  key: string;
  kind: KindId;
  label: string;
  size: number;
  ports: string[][];
  /** The part most of the ports hold; null when they are empty. */
  from: SlotView | null;
  /** The names of all that is in them, the most common first. */
  names: string[];
}
const NAMES: Record<KindId, string> = { pilot: "Pilot guns", turrets: "Turrets", shields: "Shields", power: "Power plants", coolers: "Coolers", quantum: "Quantum drive" };
const TYPES: Record<string, KindId> = { WeaponGun: "pilot", Shield: "shields", PowerPlant: "power", Cooler: "coolers", QuantumDrive: "quantum" };

export function topicsOf(page: ShipPageView): Topic[] {
  const shoots = new Set(page.guns.map((g) => g.path));
  const by = new Map<string, SlotView[]>();
  const walk = (slots: readonly SlotView[], turret: boolean) => {
    for (const s of slots) {
      const t = turret || s.system === "turrets";
      const kind = TYPES[s.itemType ?? ""];
      if (kind && s.editable && (kind !== "pilot" || shoots.has(s.path.join("/")))) {
        const key = `${kind === "pilot" && t ? "turrets" : kind} ${s.maxSize}`;
        by.set(key, [...(by.get(key) ?? []), s]);
      }
      walk(s.children, t);
    }
  };
  walk(page.slots, false);
  const order = Object.keys(NAMES);
  return [...by]
    .map(([key, slots]) => {
      const kind = key.split(" ")[0] as KindId;
      const most = [...Map.groupBy(slots, (s) => s.item).values()].sort((a, b) => b.length - a.length).map((l) => l[0]);
      return { key, kind, label: NAMES[kind], size: slots[0].maxSize, ports: slots.map((s) => s.path), from: most[0], names: most.map((s) => s.name ?? "") };
    })
    .sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind) || b.size - a.size);
}

/** What a kind of part is judged by. */
export interface Judged {
  /** Under its bars. */
  unit: string;
  better: 1 | -1;
  fmt: (v: number) => string;
  /** Which of the part's two ratings goes with it; a gun's are of its bursts
   *  and say nothing of half a minute on this ship. */
  rating: 0 | 1 | null;
}
const whole = (v: number) => Math.round(v).toLocaleString("en-US");
const mmss = (v: number) => `${Math.floor(v / 60)}:${String(Math.round(v % 60)).padStart(2, "0")}`;
const JUDGED: Record<KindId, Judged> = {
  pilot: { unit: "dps over 30 s", better: 1, fmt: whole, rating: null },
  turrets: { unit: "dps over 30 s", better: 1, fmt: whole, rating: null },
  shields: { unit: "shield HP", better: 1, fmt: whole, rating: 0 },
  power: { unit: "pips to give out", better: 1, fmt: whole, rating: 0 },
  coolers: { unit: "cooling in use", better: -1, fmt: (v) => `${Math.round(v * 100)}%`, rating: 0 },
  quantum: { unit: "for 32 Gm", better: -1, fmt: mmss, rating: 0 },
};
/** For stealth a plant and a cooler are judged by what they give away. */
export function judgedBy(kind: KindId, purpose: PurposeId): Judged {
  if (purpose === "stealth" && kind === "power") return { unit: "EM", better: -1, fmt: whole, rating: 1 };
  if (purpose === "stealth" && kind === "coolers") return { unit: "IR", better: -1, fmt: whole, rating: 1 };
  return JUDGED[kind];
}
const isGun = (kind: KindId) => kind === "pilot" || kind === "turrets";

/** A part's figure of the ship it is judged by; null where it will not do. A
 *  gun's is worked out on the ship itself. */
export function valueOf(c: CandidateView, kind: KindId, purpose: PurposeId, now: CandidateView | null): number | null {
  const i = c.impact;
  switch (kind) {
    case "shields":
      return i.shieldHealth;
    case "power":
      if (purpose !== "stealth") return i.supply;
      // Not at the price of the power the rest runs on.
      return now && (i.supply ?? 0) < (now.impact.supply ?? 0) * 0.9 ? null : i.em;
    case "coolers":
      if (purpose !== "stealth") return i.cooling;
      return (i.cooling ?? 2) > Math.max(1, now?.impact.cooling ?? 1) ? null : i.ir;
    case "quantum":
      return now && (i.quantumRangeGm ?? 0) < (now.impact.quantumRangeGm ?? 0) * 0.8 ? null : i.quantum32Gm;
    default:
      return null;
  }
}

// ── Where the parts come from ───────────────────────────────────────────────
export interface Got {
  from: FromId;
  /** aUEC for all of them; null when nothing is paid. */
  cost: number | null;
  place: string;
  /** Of them, how many you hold. */
  have: number;
}
/** How one gets `n` of a part from these sources, the cheapest way; null: not. */
export function getting(c: CandidateView, n: number, from: readonly FromId[], craftable: (c: CandidateView) => boolean): Got | null {
  const have = from.includes("held") ? Math.min(held(c), n) : 0;
  if (have >= n) return { from: "held", cost: null, place: c.owned![0].place, have };
  const left = n - have;
  if (from.includes("shops") && c.shops.length) return { from: "shops", cost: c.shops[0].price * left, place: placeOf(c.shops[0])[0], have };
  if (from.includes("craft") && craftable(c)) return { from: "craft", cost: null, place: "you have the blueprint", have };
  const ask = from.includes("players") ? asked(c) : null;
  return ask ? { from: "players", cost: ask * left, place: "from players", have } : null;
}

// ── Guns ────────────────────────────────────────────────────────────────────
/** Slower shots miss what turns, shorter ones what keeps away. */
const SHOT_SPEED = 1000;
const SHOT_RANGE = 1500;
const v = (stats: StatView[], key: string) => stats.find((s) => s.key === key)?.value ?? 0;
const shotOfStats = (s: StatView[]) => ({ physical: v(s, "dmgPhysical"), energy: v(s, "dmgEnergy"), distortion: v(s, "dmgDistortion") });
/** How many ships' armour a gun's shot gets past. */
export const hurtBy = (stats: StatView[], hulls: readonly Pick<Figures, "deflection">[]) => hulls.filter((h) => damages(shotOfStats(stats), h)).length;
/** The same as a share of them. */
export const shareHurt = (stats: StatView[], hulls: readonly Pick<Figures, "deflection">[]) => (hulls.length ? hurtBy(stats, hulls) / hulls.length : 1);

/** The guns worth working out on the ship: those that are easy to hit with
 *  (all, when none is) by what they could do, in bursts and in the long run. */
export function shortlist(list: readonly CandidateView[], hulls: readonly Pick<Figures, "deflection">[], each = 4): CandidateView[] {
  const easy = list.filter((c) => (stat(c, "speed") ?? 0) >= SHOT_SPEED && (stat(c, "range") ?? 0) >= SHOT_RANGE);
  const pool = (easy.length ? easy : list).map((c) => ({ c, share: shareHurt(c.stats, hulls) }));
  const top = (of: (c: CandidateView) => number) => [...pool].sort((a, b) => of(b.c) * b.share - of(a.c) * a.share).slice(0, each);
  return [...new Set([...top((c) => stat(c, "dps") ?? 0), ...top((c) => c.impact.gunDps ?? 0)].map((x) => x.c))];
}
/** What the guns in these ports do over half a minute. */
export const windowOf = (page: ShipPageView, ports: readonly string[][]) => {
  const at = new Set(ports.map((p) => p.join("/")));
  return page.guns.reduce((n, g) => n + (at.has(g.path) ? (g.window ?? 0) : 0), 0);
};

// ── The verdict ─────────────────────────────────────────────────────────────
export type Level = "first" | "optional" | "good";
export interface Advice {
  topic: Topic;
  level: Level;
  judged: Judged;
  /** The ship's figure now. */
  now: number | null;
  /** The swap, unless all is well. */
  to: { part: CandidateView; value: number; got: Got } | null;
  /** Guns: how many ships they can damage, now and with the swap. */
  hurts?: { now: number; to: number };
}
/** How much better a figure has to get, as a factor. */
const WORTH = 1.1;
const WORTH_FIRST = 1.25;

export interface Option {
  part: CandidateView;
  /** The ship's figure with it. */
  value: number;
  /** What it is ranked by, when not by the figure: for a gun also how many
   *  ships it damages. */
  rank?: number;
  got: Got;
}
/** The best option against what is there; `rankNow` goes with `rank`. */
export function judge(topic: Topic, purpose: PurposeId, now: number | null, options: readonly Option[], rankNow: number | null = now): Advice {
  const judged = judgedBy(topic.kind, purpose);
  const good: Advice = { topic, level: "good", judged, now, to: null };
  const gain = (o: Option) => {
    const [a, b] = [o.rank ?? o.value, rankNow ?? 0];
    if (judged.better > 0) return b > 0 ? a / b : a > 0 ? Infinity : 0;
    return a > 0 && b > 0 ? b / a : 0;
  };
  // A ship that stays cool has no use for a larger cooler.
  const cools = topic.kind === "coolers" && purpose !== "stealth";
  if (cools && (now ?? 0) <= 1) return good;
  const best = [...options].sort((a, b) => gain(b) - gain(a) || (a.got.cost ?? 0) - (b.got.cost ?? 0))[0];
  if (!best || best.part.item === topic.from?.item || gain(best) < WORTH) return good;
  const first = cools || (PURPOSES.find((p) => p.id === purpose)!.first.includes(topic.kind) && gain(best) >= WORTH_FIRST);
  return { ...good, level: first ? "first" : "optional", to: { part: best.part, value: best.value, got: best.got } };
}
/** What the purpose is about stands first. */
export const inOrder = (list: readonly Advice[], purpose: PurposeId): Advice[] => {
  const first = PURPOSES.find((p) => p.id === purpose)!.first;
  return [...list].sort((a, b) => Number(first.includes(b.topic.kind)) - Number(first.includes(a.topic.kind)));
};
export const gunsTopic = (t: Topic) => isGun(t.kind);
