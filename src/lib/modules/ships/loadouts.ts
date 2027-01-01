// A ship's loadouts to choose from: stock, what your copies are saved and
// fitted with, and the ones you saved here.

import type { SelectOption } from "@veelume/ui";
import { copyHeadings, FITTED, SAVED } from "$lib/ownedShips";
import { shipsLoadouts, shipsOwned } from "$lib/state/ships.svelte";

export function loadoutOptions(ship: string): SelectOption[] {
  const copies = shipsOwned.of(ship)?.ships ?? [];
  const heads = copyHeadings(copies);
  const which = (i: number) => (copies.length > 1 ? `, ${heads[i]}` : "");
  return [
    { value: "stock", label: "Stock" },
    ...copies.flatMap((c, i) => [{ value: `insured:${c.urn}`, label: `${SAVED}${which(i)}` }, ...(c.live ? [{ value: `live:${c.urn}`, label: `${FITTED}${which(i)}` }] : [])]),
    ...shipsLoadouts.of(ship).map((l) => ({ value: l.id, label: l.name })),
  ];
}
