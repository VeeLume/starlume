// What the Build page keeps in its address: which view shows, and what the
// Targets are narrowed to.

import { createBrowseState } from "@veelume/ui";

export const createBuildBrowse = () =>
  createBrowseState({
    view: { kind: "one", default: "", narrows: false },
    q: { kind: "text" },
    kind: { kind: "one", default: "" },
    sel: { kind: "one", default: "", narrows: false },
  });
export type BuildBrowse = ReturnType<typeof createBuildBrowse>;
