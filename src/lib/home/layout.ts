// Home's arrangement between the kit's `Dashboard`, which moves and sizes the
// cards, and `AppSettings.home_cards`, where it is kept (Rust-side, so it
// survives the webview close: frontend rule 6). Pure, so it is testable
// without components.

import type { CardSize, PlacedCard } from "@veelume/ui";
import type { HomeCardPref } from "$lib/bindings";

/** What this needs of a card: its id in the layout, and its usual size first. */
export interface CardSlot {
  key: string;
  sizes: readonly CardSize[];
}

/**
 * The saved layout as the dashboard takes it; `null` when nothing was ever
 * arranged. A card saved before cards had sizes gets its usual one. Saved
 * cards that are not available (their module is off) are left out here and
 * kept by `toPrefs`.
 */
export function toArrangement(prefs: readonly HomeCardPref[], cards: readonly CardSlot[]): PlacedCard[] | null {
  if (!prefs.length) return null;
  const byKey = new Map(cards.map((c) => [c.key, c]));
  return prefs.flatMap((p): PlacedCard[] => {
    const card = byKey.get(p.id);
    if (!card) return [];
    const size = card.sizes.find((s) => s === p.size) ?? card.sizes[0];
    return [{ key: p.id, size, ...(p.visible ? {} : { hidden: true as const }) }];
  });
}

/**
 * The layout to save for an arrangement. Saved entries for cards that are
 * not available right now (their module is disabled) are kept, each after
 * the card it followed before, so re-enabling the module restores its place.
 * `null`, the usual arrangement, forgets them too.
 */
export function toPrefs(placed: readonly PlacedCard[] | null, previous: readonly HomeCardPref[]): HomeCardPref[] {
  if (!placed) return [];
  const out: HomeCardPref[] = placed.map((c) => ({ id: c.key, visible: !c.hidden, size: c.size }));
  const present = new Set(out.map((p) => p.id));
  let anchor: string | null = null;
  for (const p of previous) {
    if (present.has(p.id)) {
      anchor = p.id;
      continue;
    }
    const at: number = anchor === null ? 0 : out.findIndex((q) => q.id === anchor) + 1;
    out.splice(at, 0, p);
    present.add(p.id);
    anchor = p.id;
  }
  return out;
}
