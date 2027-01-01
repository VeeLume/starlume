// What's new, per release: the changes worth a page in the guide. Module
// pages need no entry here, they come from the registry (a module the user
// hasn't been offered gets one, from its descriptor's pitch and setup).
//
// Releasing: a release with a change that touches something the user uses
// or set adds an entry, newest first. Only the big ones: a new page, a
// setting that moved or changed meaning, a workflow that changed. Fixes go
// to CHANGELOG.md only. A release without an entry shows no changes page,
// and no guide at all when it brings no module either.

import type { AppSettings } from "$lib/bindings";
import { compareVersions } from "$lib/home/version";

export interface GuideChange {
  kind: "new" | "changed" | "setting";
  title: string;
  body: string;
  /** Where to look: an in-app route, with the button's label. */
  href?: string;
  action?: string;
  /** A setting's current value, shown under the change ("on, 2 features
   *  allowed"); `null` shows nothing. */
  yours?: (s: AppSettings) => string | null;
}

export interface ReleaseGuide {
  version: string;
  changes: GuideChange[];
}

export const RELEASE_GUIDES: ReleaseGuide[] = [
  {
    version: "0.10.0",
    changes: [
      {
        kind: "changed",
        title: "A new look",
        body: "All pages stand in the sidebar, and the picked thing opens beside its list. Ctrl+K finds ships, items, contracts, places and settings, Ctrl+F goes to the search of the page. Contrast, text size and motion are in Settings, General.",
        href: "/settings/general",
        action: "Open Settings",
      },
      {
        kind: "new",
        title: "Ships rates and compares",
        body: "Every ship has ratings from 1 to 10 against its class, 5 is typical. In Build, Targets shows which ships your guns can damage, and Check-up says which part to change first. Compare sets up to four ships or loadouts side by side.",
        href: "/ships",
        action: "Open Ships",
      },
      {
        kind: "changed",
        title: "The map follows your ship",
        body: "Planets and moons show their real ground, down to any outpost. With the game's telemetry on, the map shows your ship, its jump, how far the quantum fuel goes and the nearest stops worth making.",
        href: "/map",
        action: "Open Map",
      },
      {
        kind: "setting",
        title: "One page for the overlay",
        body: "Place every piece on a picture of your own screen. New pieces lead you to a target and down to the ground, show the stopping distance, and warn with \"Pull up\" and \"No air\". Mining's overlay settings moved here as well.",
        href: "/overlay",
        action: "Open Overlay",
        yours: (s) => (s.overlay_enabled ? "on" : "off"),
      },
      {
        kind: "changed",
        title: "Mining leads with the plan",
        body: "The calculator starts with how to crack the rock. Loadouts says which swaps would crack more, and Crew shows what your group cracks together.",
        href: "/mining",
        action: "Open Mining",
      },
    ],
  },
  {
    version: "0.9.0",
    changes: [
      {
        kind: "new",
        title: "Items",
        body: "Every item in the game and each way to get it: shops, the player market, crafting, missions and loot. Loot shows a picture of the box to look for and the chance that it holds the item. Plan or bookmark an item from its row.",
        href: "/catalog",
        action: "Open Items",
      },
      {
        kind: "new",
        title: "Map",
        body: "Stanton, Pyro and Nyx, from the whole system down to the outposts on a moon. Point at a place for what there is, or pick one or more services to see who has them. Click a station to look around it in 3D, and zoom in further for the floor plans that some of them have. The map button on an item's loot shows where it drops.",
        href: "/map",
        action: "Open Map",
      },
      {
        kind: "changed",
        title: "The Session Log adds up",
        body: "Pick 7, 30 or 90 days to see your balance, time played, missions and income over time, and which ship and contract stood out. Your sessions are listed beside it.",
        href: "/session",
        action: "Open Session Log",
      },
    ],
  },
  {
    version: "0.8.0",
    changes: [
      {
        kind: "setting",
        title: "Telemetry for Star Citizen 5.0",
        body: "5.0 sends telemetry only with two lines in the channel's user.cfg. Settings, Game data adds them for each installed channel and can take them out again. Restart the game afterwards.",
        href: "/settings/game-data",
        action: "Open Game data",
        yours: (s) => (s.telemetry_enabled ? "on" : "off"),
      },
      {
        kind: "new",
        title: "The overlay",
        body: "A click-through window over the game. Its mining layer reads the scan panel in a mining ship and shows how to crack the rock with your loadout. Checked on the Golem at 2560x1440; other ships and sizes are read but not checked.",
        href: "/overlay",
        action: "Open Overlay",
        yours: (s) => (s.overlay_enabled ? "on" : "off"),
      },
    ],
  },
  {
    version: "0.7.0",
    changes: [
      {
        kind: "changed",
        title: "Plan and Bookmark",
        body: "Two icons at the end of a row on Ships, Crafting, Contracts and Mining: Plan to work on it now, Bookmark to keep it for later. What you marked as wanted in Crafting is now a bookmark.",
        href: "/plans",
        action: "Open Plans",
      },
      {
        kind: "changed",
        title: "Plans finds the way",
        body: "A blueprint to earn follows the path to its nearest mission and says the runs it takes; a rank to reach says the time. The page keeps the plan you focus on beside all your plans, and you can drag them into the order you want.",
        href: "/plans",
        action: "Open Plans",
      },
      {
        kind: "setting",
        title: "Capture full sessions",
        body: "Settings → Game data can keep everything the game reported during each session, compressed on this PC: about 1.5 MB an hour of play. Off unless you turn it on.",
        href: "/settings/game-data",
        action: "Open Game data",
        yours: (s) => (s.session_capture ? "on" : "off"),
      },
    ],
  },
  {
    version: "0.6.0",
    changes: [
      {
        kind: "changed",
        title: "My Items opens on your gear",
        body: "Every place leads with what you crafted, your full armour sets and your kitted weapons. One field above the list holds the place, the kind and your search: type a word, or Backspace to step back out.",
        href: "/items",
        action: "Open My Items",
      },
      {
        kind: "new",
        title: "Try a part as crafted",
        body: "In the part picker of Ships and Mining, set a fitted part to crafted at a quality: the page's figures follow its recipe.",
        href: "/ships/build",
        action: "Open Build",
      },
      {
        kind: "changed",
        title: "Saved and Fitted now",
        body: "A ship you own twice says which copy is which. Saved is what a claim restores, Fitted now what is on it, on Ships and in My Items alike.",
        href: "/ships/build",
        action: "Open Build",
      },
    ],
  },
  {
    version: "0.5.0",
    changes: [
      {
        kind: "new",
        title: "Ship holo",
        body: "On Build, your ship is a hologram of what is fitted. Drag it to turn it, point at a part to find it, click it for the ship's stats. The switch on the card shows the picture instead.",
        href: "/ships/build",
        action: "Open Build",
      },
      {
        kind: "new",
        title: "Settings → Performance",
        body: "How much memory Starlume is using right now.",
        href: "/settings/performance",
        action: "Open",
      },
    ],
  },
  {
    version: "0.3.0",
    changes: [
      {
        kind: "changed",
        title: "Settings → About",
        body: "The version, the update check and running setup again moved here from General. Earlier releases' guides are listed there too.",
        href: "/settings/about",
        action: "Open",
      },
    ],
  },
  {
    version: "0.2.0",
    changes: [
      {
        kind: "new",
        title: "Home",
        body: "A game status card for each installed channel: its version, its game data, whether your build is current, your text patch. News and your modules beside it; Customize hides and orders the cards.",
        href: "/",
        action: "Open Home",
      },
      {
        kind: "new",
        title: "News",
        body: "The LIVE patch notes in short, the dev cycle as a timeline, the newest comm-links.",
        href: "/news",
        action: "Open News",
      },
      {
        kind: "setting",
        title: "Allow unofficial API calls",
        body: "The game-services switch is now one opt-in for every RSI and CIG service Starlume is not an official client of, Spectrum included. Your choice and per-feature toggles carried over.",
        href: "/settings/online",
        action: "Review",
        yours: (s) => {
          if (!s.grpc_enabled) return "off";
          const n = s.grpc_features.length;
          return `on, ${n} feature${n === 1 ? "" : "s"} allowed`;
        },
      },
      {
        kind: "changed",
        title: "Text Patching",
        body: "One page that fits the window: your installs on the left, the selected patcher's options and a preview on the right.",
        href: "/langpatch",
        action: "Open",
      },
    ],
  },
];

/** The release guides newer than `seen`, up to the running version. */
export function guidesSince(seen: string | null, current: string): ReleaseGuide[] {
  return RELEASE_GUIDES.filter(
    (g) => (seen === null || compareVersions(g.version, seen) > 0) && compareVersions(g.version, current) <= 0,
  );
}
