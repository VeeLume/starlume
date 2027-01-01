// What a ship is fitted with, in a few lines: alike parts as one, system by
// system. Pure.

import type { SlotView, SystemView } from "$lib/bindings";

/** The systems a player picks parts for, in the order Build shows them. */
export const FITTED_SYSTEMS: SystemView[] = ["weapons", "missiles", "countermeasures", "shields", "powerPlants", "coolers", "quantum", "radar"];
/** What only holds another part. */
const MOUNTS = new Set(["Turret", "TurretBase", "MissileLauncher", "WeaponAttachment", "Misc"]);

export interface FittedPart {
  item: string;
  name: string;
  size: number;
  n: number;
}

/** A launcher by what it throws: "Joker Defcon - Decoy Launcher" is its
 *  ship's own name for it. */
const nameOf = (s: SlotView) => (s.itemType === "WeaponDefensive" ? (s.name!.split(" - ").at(-1) ?? s.name!) : s.name!);

export function fittedParts(slots: readonly SlotView[]): Map<SystemView, FittedPart[]> {
  const out = new Map<SystemView, FittedPart[]>(FITTED_SYSTEMS.map((s) => [s, []]));
  const walk = (level: readonly SlotView[]) => {
    for (const s of level) {
      const list = out.get(s.system);
      if (list && s.item && s.name && !MOUNTS.has(s.itemType ?? "")) {
        const same = list.find((p) => p.item === s.item);
        if (same) same.n++;
        else list.push({ item: s.item, name: nameOf(s), size: s.size, n: 1 });
      }
      walk(s.children);
    }
  };
  walk(slots);
  for (const [system, list] of out) if (!list.length) out.delete(system);
  return out;
}

export const partText = (p: FittedPart) => (p.n > 1 ? `${p.n}× ${p.name}` : p.name);
