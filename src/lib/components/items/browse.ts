// What My Items' pages keep in the address (frontend rule 7), one each: the
// place and the kind, which hold together, what narrows them, and what is
// picked.

import { createBrowseState } from "@veelume/ui";

export function ownedBrowse(kind: string, sort: string) {
  return createBrowseState({
    q: { kind: "text" },
    /** A place's id, or an area's (`model/places`). */
    at: { kind: "one", default: "" },
    kind: { kind: "one", default: kind, narrows: false },
    part: { kind: "one", default: "" },
    /** Items: what on ships, or no longer working, is in the list too. */
    show: { kind: "one", default: "" },
    /** Resources: the lowest quality. */
    min: { kind: "one", default: "" },
    /** A row's key, or the tree id of a thing (`item:…`, `ship:…`). */
    sel: { kind: "one", default: "", narrows: false },
    sort: { kind: "one", default: sort, narrows: false },
  });
}
export type OwnedBrowse = ReturnType<typeof ownedBrowse>;
