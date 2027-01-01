// The check-up of the open ship: its verdicts, worked out with the backend's
// own figures. Every gun worth a try is put on the ship and read from its
// page. Kept until the ship, its parts or the question change.

import { commands, type CandidateView, type EditView, type FleetShipView, type ShipPageView } from "$lib/bindings";
import { damages, figuresOfPage } from "$lib/modules/ships/model/fight";
import { getting, gunsTopic, hurtBy, inOrder, judge, shareHurt, shortlist, topicsOf, valueOf, windowOf, type Advice, type FromId, type Option, type PurposeId } from "$lib/modules/ships/model/checkup";
import { shipsUi } from "./ships.svelte";

/** Where parts may come from; kept while the app runs. */
export const checkup = $state({ from: ["shops", "held"] as FromId[] });

let _advice = $state.raw<Advice[] | null>(null);
let _page = $state.raw<ShipPageView | null>(null);
let _after = $state.raw<ShipPageView | null>(null);
let _error = $state("");
let _key = "";
let _seq = 0;
let _afterSeq = 0;
/** Of one loadout: what the same question was answered with. */
let _asked = { of: "", lists: new Map<string, Promise<CandidateView[]>>(), pages: new Map<string, Promise<ShipPageView>>() };

export const shipsCheckup = {
  /** Null while the first check runs. */
  get advice() {
    return _advice;
  },
  /** The ship as it is, in combat mode. */
  get page() {
    return _page;
  },
  /** With the picked swaps fitted. */
  get after() {
    return _after;
  },
  get error() {
    return _error;
  },
};

const loadoutNow = () => $state.snapshot({ ship: shipsUi.ship, edits: shipsUi.edits[shipsUi.ship] ?? [] });
const powerNow = () => $state.snapshot({ mode: "scm" as const, off: shipsUi.off[shipsUi.ship] ?? [], levels: shipsUi.levels[shipsUi.ship] ?? [] });
function once<T>(map: Map<string, Promise<T>>, key: string, ask: () => Promise<{ status: "ok"; data: T } | { status: "error"; error: { message: string } }>): Promise<T> {
  const has = map.get(key);
  if (has) return has;
  const made = ask().then((r) => {
    if (r.status === "ok") return r.data;
    throw new Error(r.error.message);
  });
  map.set(key, made);
  made.catch(() => map.delete(key));
  return made;
}
/** The open ship with these edits on top. */
function pageWith(channel: string, more: readonly EditView[]): Promise<ShipPageView> {
  const loadout = loadoutNow();
  return once(_asked.pages, JSON.stringify(more), () => commands.shipsView(channel, { ...loadout, edits: [...loadout.edits, ...more] }, powerNow()));
}
const editsOf = (a: Advice): EditView[] => (a.to ? a.topic.ports.map((path) => ({ path, item: a.to!.part.item })) : []);

export async function loadCheckup(channel: string, purpose: PurposeId, hulls: readonly FleetShipView[], craftable: (c: CandidateView) => boolean, blueprints: number): Promise<void> {
  const of = JSON.stringify([channel, loadoutNow(), powerNow()]);
  const key = JSON.stringify([of, purpose, checkup.from, hulls.length, blueprints]);
  if (key === _key) return;
  const another = _asked.of !== of;
  if (another) _asked = { of, lists: new Map(), pages: new Map() };
  const from = [...checkup.from];
  _key = key;
  const seq = ++_seq;
  _error = "";
  try {
    const now = await pageWith(channel, []);
    const advice = await Promise.all(
      topicsOf(now).map(async (topic) => {
        const list = await once(_asked.lists, topic.key, () => commands.shipsCandidates(channel, loadoutNow(), powerNow(), topic.ports, null));
        const fitted = list.find((c) => c.fitted) ?? null;
        const offers = list.flatMap((part) => {
          const got = getting(part, topic.ports.length, from, craftable);
          return got && !part.fitted ? [{ part, got }] : [];
        });
        if (!gunsTopic(topic)) {
          const at = fitted && valueOf(fitted, topic.kind, purpose, null);
          const options = offers.flatMap((o): Option[] => {
            const value = valueOf(o.part, topic.kind, purpose, fitted);
            return value === null ? [] : [{ ...o, value }];
          });
          return judge(topic, purpose, at, options);
        }
        const dps = windowOf(now, topic.ports);
        // Mixed guns: each brings its own share of ships.
        const at = new Set(topic.ports.map((p) => p.join("/")));
        const shot = now.guns.filter((g) => at.has(g.path));
        const figures = figuresOfPage(now).guns.filter((g) => g.turret === (topic.kind === "turrets"));
        const share = (name: string) => hulls.filter((h) => figures.some((g) => g.item === name && damages(g.shot, h))).length / Math.max(hulls.length, 1);
        const items = new Map<string, string>();
        const walk = (slots: ShipPageView["slots"]) => slots.forEach((s) => (s.item && items.set(s.path.join("/"), s.item), walk(s.children)));
        walk(now.slots);
        const rankNow = shot.reduce((n, g) => n + (g.window ?? 0) * share(items.get(g.path) ?? ""), 0);
        const options = await Promise.all(
          shortlist(
            offers.map((o) => o.part),
            hulls,
          ).map(async (part): Promise<Option> => {
            const page = await pageWith(
              channel,
              topic.ports.map((path) => ({ path, item: part.item })),
            );
            const value = windowOf(page, topic.ports);
            return { part, value, rank: value * shareHurt(part.stats, hulls), got: offers.find((o) => o.part === part)!.got };
          }),
        );
        const verdict = judge(topic, purpose, dps, options, rankNow);
        const mine = figures.filter((g) => shot.some((s) => items.get(s.path) === g.item));
        const hurtNow = hulls.filter((h) => mine.some((g) => damages(g.shot, h))).length;
        return { ...verdict, hurts: { now: hurtNow, to: verdict.to ? hurtBy(verdict.to.part.stats, hulls) : hurtNow } };
      }),
    );
    if (seq !== _seq) return;
    _page = now;
    _advice = inOrder(advice, purpose);
  } catch (e) {
    if (seq !== _seq) return;
    _key = "";
    _error = e instanceof Error ? e.message : String(e);
  }
}

/** The ship with these swaps fitted together, for what they change. */
export async function loadAfter(channel: string, swaps: readonly Advice[]): Promise<void> {
  const seq = ++_afterSeq;
  const page = await pageWith(channel, swaps.flatMap(editsOf)).catch(() => null);
  if (seq === _afterSeq) _after = page;
}

/** The view is left: what it held goes ("Cooked data is evictable"). */
export function dropCheckup(): void {
  _seq++;
  _afterSeq++;
  _key = "";
  _advice = _page = _after = null;
  _asked = { of: "", lists: new Map(), pages: new Map() };
}
