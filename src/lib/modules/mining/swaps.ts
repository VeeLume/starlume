// Which part to swap in a loadout: every swap worth measuring, the best one
// per part, and a try-out in a few words. What a swap comes to is measured
// elsewhere (Loadouts.svelte); here are only its whole points.

import type { LaserInputView, MiningCatalogView } from "$lib/bindings";
import { FX_COLUMNS, familyOf, fxOf, laserShort, moduleShort } from "./format";
import { withPart } from "./parts";

/** What a loadout comes to, in points of 100. `main`: you crack it (or its
 *  clean cracks on one rock); `second`: it can break it at all (or it
 *  overcharges). */
export interface Figures {
  main: number;
  second: number;
}

export interface Swap {
  /** The part it replaces: `L<head>` or `S<head>:<slot>`. */
  target: string;
  head: number;
  id: string;
  /** What is there now; null: an empty slot. */
  was: string | null;
  lasers: LaserInputView[];
}

/** The modules that change how a rock cracks, families together, the ones
 *  that are always on first. */
export const crackingModules = (catalog: MiningCatalogView) =>
  catalog.modules
    .filter((m) => {
      const fx = fxOf(m.modifiers, m.powerMultiplier);
      return FX_COLUMNS.some((c) => fx[c.key] !== 0);
    })
    .sort((a, b) => {
      const [x, y] = [familyOf(a.name), familyOf(b.name)];
      return Number(a.active) - Number(b.active) || x.family.localeCompare(y.family) || x.tier - y.tier;
    });

const slotsOf = (catalog: MiningCatalogView, l: LaserInputView) => catalog.lasers.find((x) => x.id === l.laser)?.moduleSlots ?? 0;
const kit = (l: LaserInputView) => l.modules.filter(Boolean).sort();

/** The heads as they are measured: the order of a head's modules and who sits
 *  there change nothing, so the same ship is one solve. */
export const plain = (lasers: LaserInputView[]): LaserInputView[] =>
  lasers.map((l) => ({ ...l, modules: kit(l), who: null, crew: null, distanceM: null, off: false }));

/** Every single swap, one per part: a laser of the same size, or a module
 *  that changes cracking. Heads that are the same, and modules that are the
 *  same within a head, are asked once. */
export function swapsOf(catalog: MiningCatalogView, lasers: LaserInputView[]): Swap[] {
  const modules = crackingModules(catalog);
  const heads = new Set<string>();
  const out: Swap[] = [];
  lasers.forEach((l, head) => {
    const same = JSON.stringify([l.laser, kit(l), l.quality ?? null]);
    if (heads.has(same)) return;
    heads.add(same);
    const add = (target: string, was: string | null, ids: string[]) =>
      ids.filter((id) => id !== was).forEach((id) => out.push({ target, head, id, was, lasers: withPart(catalog, lasers, target, id) }));
    const size = catalog.lasers.find((x) => x.id === l.laser)?.size;
    add(`L${head}`, l.laser, catalog.lasers.filter((x) => x.size === size).map((x) => x.id));
    const slots = new Set<string | null>();
    for (let s = 0; s < slotsOf(catalog, l); s++) {
      const was = l.modules[s] ?? null;
      if (slots.has(was)) continue;
      slots.add(was);
      add(`S${head}:${s}`, was, modules.map((m) => m.id));
    }
  });
  return out;
}

/** The heads to try lasers on: where the laser on now took fewer modules than
 *  the saved one, the rest come along, so a laser with room for them has them
 *  again. */
export function withSpares(
  catalog: MiningCatalogView,
  saved: LaserInputView[] | null,
  lasers: LaserInputView[],
  head: number,
): LaserInputView[] {
  const was = saved?.[head];
  const l = lasers[head];
  if (!was || !l) return lasers;
  const slots = slotsOf(catalog, l);
  const spare = was.modules.slice(slots);
  if (!spare.length || l.modules.length < slots) return lasers;
  return lasers.map((x, i) => (i === head ? { ...x, modules: [...l.modules.slice(0, slots), ...spare] } : x));
}

export interface Best extends Swap {
  to: Figures;
}

/** The swaps that gain the most of `by`, `most` at the most: the best per
 *  part, a new part named once (at the head where it does best), none that
 *  gains less than `least` points or is in `skip`. */
export function bestSwaps(
  swaps: { swap: Swap; to: Figures | null | undefined }[],
  now: Figures,
  by: keyof Figures,
  { least, most, skip = [] }: { least: number; most: number; skip?: Swap[] },
): Best[] {
  const other = by === "main" ? "second" : "main";
  const better = (a: Best, b: Best) => b.to[by] - a.to[by] || b.to[other] - a.to[other];
  const parts = new Map<string, Best>();
  for (const { swap, to } of swaps) {
    if (!to || to[by] - now[by] < least || skip.some((s) => s.target === swap.target && s.id === swap.id)) continue;
    const x = { ...swap, to };
    const best = parts.get(swap.target);
    if (!best || better(x, best) < 0) parts.set(swap.target, x);
  }
  const named = new Set<string>();
  return [...parts.values()]
    .sort(better)
    .filter((x) => !named.has(x.id) && named.add(x.id))
    .slice(0, most);
}

const without = (from: string[], less: string[]) => {
  const rest = [...less];
  return from.filter((x) => {
    const at = rest.indexOf(x);
    if (at < 0) return true;
    rest.splice(at, 1);
    return false;
  });
};

/** Which slots of a head hold something the saved head does not. A module
 *  that moved up into an emptied slot is not a change. */
export function changedSlots(saved: LaserInputView | undefined, now: LaserInputView, slots: number): boolean[] {
  const fresh = without(now.modules, saved?.modules ?? []);
  const gone = without(saved?.modules ?? [], now.modules).length - fresh.length;
  let empty = Math.max(0, gone);
  return Array.from({ length: slots }, (_, s) => {
    const id = now.modules[s];
    if (!id) return empty-- > 0;
    // The last ones of a kind are the new ones.
    const later = now.modules.slice(s).filter((x) => x === id).length;
    return later <= fresh.filter((x) => x === id).length;
  });
}

/** A try-out against the saved loadout: the one part it changed with what was
 *  there, else how many. */
export function tryWords(catalog: MiningCatalogView, saved: LaserInputView[], now: LaserInputView[]): { name: string; detail: string } {
  const laser = (id: string) => laserShort(catalog.lasers.find((l) => l.id === id)?.name ?? "Unknown laser");
  const module = (id: string | undefined) => (id ? moduleShort(catalog.modules.find((m) => m.id === id)?.name ?? "Unknown module") : undefined);
  const out: { name: string; detail: string }[] = [];
  for (let i = 0; i < Math.max(saved.length, now.length); i++) {
    const [a, b] = [saved[i], now[i]];
    if (!a || !b) {
      out.push({ name: laser((a ?? b).laser), detail: a ? "taken off" : "added" });
      continue;
    }
    if (a.laser !== b.laser) out.push({ name: laser(b.laser), detail: `for ${laser(a.laser)}` });
    else if ((a.quality ?? null) !== (b.quality ?? null))
      out.push({ name: laser(b.laser), detail: b.quality == null ? "as sold" : `crafted at ${b.quality}` });
    const fresh = without(b.modules, a.modules);
    const gone = without(a.modules, b.modules);
    // A laser with fewer slots drops modules by itself.
    const n = a.laser === b.laser ? Math.max(fresh.length, gone.length) : fresh.length;
    for (let k = 0; k < n; k++) out.push({ name: module(fresh[k]) ?? "Empty", detail: `for ${module(gone[k]) ?? "an empty slot"}` });
  }
  if (!out.length) return { name: "As saved", detail: "" };
  return out.length === 1 ? out[0] : { name: `${out.length} changes`, detail: "" };
}
