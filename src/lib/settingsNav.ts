// Settings categories as data (the kit scaffold's contract): adding a
// setting is one entry here plus one small page under /settings/<id>.

import { Blocks, Database, Gauge, Globe, Info, Layers, SlidersHorizontal, UserRound } from "lucide-svelte";
import type { SettingsCategory } from "@veelume/ui";
import { SHOW_UNRELEASED } from "$lib/unreleased";

export const settingsCategories: SettingsCategory[] = [
  {
    id: "general",
    label: "General",
    description: "Tray behavior, startup",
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
  // The overlay over the game: unreleased until its first layer ships.
  ...(SHOW_UNRELEASED
    ? [
        {
          id: "overlay",
          label: "Overlay",
          description: "A layer over the game while you play",
          icon: Layers,
          path: "/settings/overlay",
        },
      ]
    : []),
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
