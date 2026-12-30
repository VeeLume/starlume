// My Items (items) — the player's items and ships: where they are, what is
// fitted to what, and the saved loadouts. Rust half: src-tauri/src/items.rs
// (orchestration) over svc-dossier's inventory tier.

import { Package } from "lucide-svelte";
import { itemsStore } from "$lib/state/items.svelte";
import type { ModuleDescriptor } from "../types";
import { card as summary } from "./SummaryCard.svelte";

export const itemsModule: ModuleDescriptor = {
  id: "items",
  name: "My Items",
  description:
    "Find any item or ship you own: where it is, what it is fitted to, and your saved loadouts.",
  pitch: [
    "Where everything is, by system, planet and station",
    "Fitted, saved and stock loadouts side by side",
    "Crafted stats and resources by quality",
  ],
  needsGame: true,
  unofficial: [
    { feature: "items", required: true },
    { feature: "loadouts", required: false },
  ],
  nav: [
    {
      href: "/items",
      label: "My Items",
      icon: Package,
      pages: [
        { path: "/items", label: "Items", count: () => itemsStore.counts?.items },
        { path: "/items/ships", label: "Ships", count: () => itemsStore.counts?.ships },
        { path: "/items/resources", label: "Resources", count: () => itemsStore.counts?.resources },
      ],
    },
  ],
  homeCards: [{ id: "summary", title: "My Items", content: summary, sizes: ["1x1", "2x1", "1x2"] }],
};
