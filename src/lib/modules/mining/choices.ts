// The options of one part of a ship, for the list that opens on it (Loadouts
// and Crew). What each comes to is measured by the page.

import type { LaserInputView, MiningCatalogView } from "$lib/bindings";
import { laserShort, moduleShort } from "./format";
import type { TipPart } from "./hovercard.svelte";
import { target, withPart } from "./parts";
import { crackingModules, withSpares } from "./swaps";
import { laserTip, moduleTip } from "./tips";

/** The part whose options are open: the heads as they were then, so each pick
 *  goes in the same place, and the one picked last. */
export interface OpenPart {
  key: string;
  from: LaserInputView[];
  picked: string | null;
}
export interface Choice {
  /** Null: the slot left empty. */
  id: string | null;
  name: string;
  what: string;
  tip: TipPart | null;
  /** The heads with it. */
  lasers: LaserInputView[];
}
type Saved = LaserInputView[] | null;

/** What is at a place; null: nothing. */
export function partAt(lasers: LaserInputView[], key: string): string | null {
  const t = target(key);
  const l = lasers[t.head];
  return (t.laser ? l?.laser : l?.modules[t.slot]) || null;
}

const fromOf = (catalog: MiningCatalogView, saved: Saved, lasers: LaserInputView[], key: string) => {
  const t = target(key);
  return t.laser ? withSpares(catalog, saved, lasers, t.head) : lasers;
};
export const openPart = (catalog: MiningCatalogView, saved: Saved, lasers: LaserInputView[], key: string): OpenPart => ({
  key,
  from: fromOf(catalog, saved, lasers, key),
  picked: partAt(lasers, key),
});

/** The heads with the open part picked. */
export const pickPart = (catalog: MiningCatalogView, part: OpenPart, id: string | null): LaserInputView[] => withPart(catalog, part.from, part.key, id);

/** The heads with the open laser crafted at a quality (null: as sold), and the
 *  part still open on them. */
export function craftPart(catalog: MiningCatalogView, saved: Saved, lasers: LaserInputView[], part: OpenPart, quality: number | null) {
  const { head } = target(part.key);
  const next = lasers.map((l, i) => (i === head ? { ...l, quality } : l));
  return { lasers: next, open: { ...part, from: fromOf(catalog, saved, next, part.key) } };
}

/** Every part that fits there. */
export function choicesOf(catalog: MiningCatalogView, saved: Saved, part: OpenPart): Choice[] {
  const t = target(part.key);
  const fitted = saved?.[t.head] ? partAt(saved, part.key) : undefined;
  const make = (id: string | null, name: string, what: string, tip: TipPart | null): Choice => {
    const lasers = pickPart(catalog, part, id);
    const quality = t.laser ? (lasers[t.head]?.quality ?? null) : null;
    return { id, name, what: quality !== null ? `Crafted at ${quality}` : id === fitted ? "Fitted" : what, tip, lasers };
  };
  if (t.laser) {
    const size = catalog.lasers.find((l) => l.id === part.from[t.head]?.laser)?.size;
    return catalog.lasers
      .filter((l) => size === undefined || l.size === size)
      .map((l) =>
        make(l.id, laserShort(l.name), size === undefined ? `Size ${l.size}` : `${l.moduleSlots || "No"} module slot${l.moduleSlots === 1 ? "" : "s"}`, laserTip(l)),
      );
  }
  const cracking = crackingModules(catalog);
  const cracks = new Set(cracking.map((m) => m.id));
  return [
    make(null, "Empty", "", null),
    ...[...cracking, ...catalog.modules.filter((m) => !cracks.has(m.id))].map((m) =>
      make(m.id, moduleShort(m.name), !cracks.has(m.id) ? "No effect on the crack" : m.active ? "Switched on by hand" : "", moduleTip(m)),
    ),
  ];
}

/** The heads with the part that is fitted there, which the options are read
 *  against; null on a head that is not saved. */
export function fittedWith(catalog: MiningCatalogView, saved: Saved, part: OpenPart): LaserInputView[] | null {
  const { laser, head } = target(part.key);
  const was = saved?.[head];
  if (!saved || !was) return null;
  const fitted = pickPart(catalog, part, partAt(saved, part.key));
  return laser ? fitted.map((l, i) => (i === head ? { ...l, quality: was.quality ?? null } : l)) : fitted;
}

/** What the options are instead of; "" on a head that is not saved. */
export function insteadOf(names: Map<string, string>, saved: Saved, part: OpenPart): string {
  if (!saved?.[target(part.key).head]) return "";
  const id = partAt(saved, part.key);
  return id === null ? "an empty slot" : laserShort(moduleShort(names.get(id) ?? "Unknown part"));
}
