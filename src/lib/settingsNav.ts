// Settings categories as data (the kit scaffold's contract): adding a
// setting is one entry here plus one small page under /settings/<id>.

import { Blocks, Database, Gauge, Globe, Info, SlidersHorizontal, UserRound } from "lucide-svelte";
import type { Found, SettingsCategory } from "@veelume/ui";
import { SHOW_UNRELEASED } from "$lib/unreleased";

export const settingsCategories: SettingsCategory[] = [
  {
    id: "general",
    label: "General",
    description: "Tray, startup, contrast, text size",
    icon: SlidersHorizontal,
    path: "/settings/general",
  },
  {
    id: "game-data",
    label: "Game data",
    description: "Installs, cached builds, the patch archive, the game's log and telemetry",
    icon: Database,
    path: "/settings/game-data",
  },
  {
    id: "modules",
    label: "Modules",
    description: "Enable or disable feature modules",
    icon: Blocks,
    path: "/settings/modules",
  },
  {
    id: "online",
    label: "Online & privacy",
    description: "Network master switch, unofficial-API consent",
    icon: Globe,
    path: "/settings/online",
  },
  // Server + Discord serve only the unreleased friends/community layer.
  ...(SHOW_UNRELEASED
    ? [
        {
          id: "account",
          label: "Account",
          description: "Server URL, Discord sign-in",
          icon: UserRound,
          path: "/settings/account",
        },
      ]
    : []),
  {
    id: "performance",
    label: "Performance",
    description: "How much memory Starlume is using",
    icon: Gauge,
    path: "/settings/performance",
  },
  {
    id: "about",
    label: "About",
    description: "Version, updates, what's new, setup",
    icon: Info,
    path: "/settings/about",
  },
];

/** What Ctrl+K finds of them: also by what a page is about, "telemetry" or "tray". */
export function findSettings(query: string): Found[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return settingsCategories
    .filter((c) => words.every((w) => `settings ${c.label} ${c.description}`.toLowerCase().includes(w)))
    .map((c) => ({ key: `settings:${c.id}`, label: c.label, detail: c.description, icon: c.icon, kind: "Settings", href: c.path }));
}
