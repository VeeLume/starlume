// A loadout's parts, edited one at a time.

import type { LaserInputView, MiningCatalogView } from "$lib/bindings";

/** A picker target: `L<head>` (the laser) or `S<head>:<slot>` (a module). */
export function target(key: string): { laser: boolean; head: number; slot: number } {
  const laser = key.startsWith("L");
  return { laser, head: Number(key.slice(1).split(":")[0]), slot: laser ? -1 : Number(key.split(":")[1]) };
}

/** The heads with one part swapped: a laser (keeping the modules it has
 *  slots for) or a module (`null`: the slot emptied). */
export function withPart(
  catalog: MiningCatalogView,
  lasers: LaserInputView[],
  key: string,
  id: string | null,
): LaserInputView[] {
  const t = target(key);
  const current = lasers[t.head] ?? null;
  if (t.laser) {
    const slots = catalog.lasers.find((l) => l.id === id)?.moduleSlots ?? 0;
    const next = {
      ...(current ?? { modules: [], owner: lasers[0]?.owner ?? 0, who: null, crew: null, distanceM: null, off: false }),
      laser: id ?? "",
      // A crafted mark belongs to the laser it was set on.
      quality: current && current.laser === id ? (current.quality ?? null) : null,
    };
    next.modules = next.modules.slice(0, slots);
    return current ? lasers.map((l, i) => (i === t.head ? next : l)) : [...lasers, next];
  }
  return lasers.map((l, i) => {
    if (i !== t.head) return l;
    const modules = [...l.modules];
    if (id) modules[t.slot] = id;
    else modules.splice(t.slot, 1);
    return { ...l, modules: modules.filter(Boolean) };
  });
}
