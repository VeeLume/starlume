// What is fitted differently from another loadout of the same ship. Pure.

import type { SlotView } from "$lib/bindings";

export interface PartChange {
  paths: string[][];
  /** The slots now, for what they are and where the part is sold. */
  now: SlotView;
  /** The part before; null: the port was empty. */
  was: SlotView | null;
}

const key = (s: SlotView) => s.path.join("/");
/** The same part, crafted the same. */
const same = (a: SlotView, b: SlotView) => a.item === b.item && JSON.stringify(a.crafted?.slots ?? null) === JSON.stringify(b.crafted?.slots ?? null) && a.crafted?.quality === b.crafted?.quality;

/** Every slot by its port, what hangs below included. */
export function byPort(slots: readonly SlotView[], out = new Map<string, SlotView>()): Map<string, SlotView> {
  for (const s of slots) {
    out.set(key(s), s);
    byPort(s.children, out);
  }
  return out;
}

/** The topmost ports that differ, alike ones as one change. What hangs in a
 *  swapped mount comes with the mount. */
export function changesBetween(now: readonly SlotView[], before: readonly SlotView[]): PartChange[] {
  const was = byPort(before);
  const out: PartChange[] = [];
  const walk = (slots: readonly SlotView[]) => {
    for (const s of slots) {
      const b = was.get(key(s)) ?? null;
      if (b ? same(s, b) : !s.item) {
        walk(s.children);
        continue;
      }
      const alike = out.find((c) => same(c.now, s) && (c.was && b ? same(c.was, b) : c.was === b));
      if (alike) alike.paths.push(s.path);
      else out.push({ paths: [s.path], now: s, was: b?.item ? b : null });
    }
  };
  walk(now);
  return out;
}
