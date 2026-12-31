// What stands on a floor map: each kind's name, hue and icon. A card, its
// printer and the doors it opens share one hue; the icon tells them apart.

import type { DoorNeed, PlaceKind } from "$lib/bindings";

export type SpotKind = PlaceKind | `door_${DoorNeed}`;

export interface Look {
  /** On the button that shows only these. */
  many: string;
  hue: string;
  /** An icon path on a 24 px grid, stroked. */
  icon: string;
  /** Names that say nothing the icon does not: found all over a place, so
   *  a small mark, and in the list only on request. */
  quiet?: string[];
}

const CARD = "M2 5h20v14H2zM2 9.5h20M6 15h4";
const DOOR = "M6 3h12v18H6zM2 21h20M14.5 12v1";

/** In the order of the buttons and of the list. */
export const LOOK: Record<SpotKind, Look> = {
  entrance: { many: "Ways in", hue: "--primary", icon: "M14 3h6v18h-6M3 12h11M9.5 7.5 14 12l-4.5 4.5" },
  exit: { many: "Ways out", hue: "--text", icon: "M10 3H4v18h6M9 12h12M16.5 7.5 21 12l-4.5 4.5" },
  card_blue: { many: "Blue card printers", hue: "--hue-sky", icon: CARD },
  door_blue: { many: "Blue card doors", hue: "--hue-sky", icon: DOOR },
  card_red: { many: "Red card printers", hue: "--hue-rose", icon: CARD },
  door_red: { many: "Red card doors", hue: "--hue-rose", icon: DOOR },
  door_yellow: { many: "Yellow card doors", hue: "--hue-sand", icon: DOOR },
  fuse: { many: "Fuse spots", hue: "--hue-apricot", icon: "M13 2 4 14h7l-1 8 9-12h-7z" },
  fusebox: { many: "Fuse boxes", hue: "--hue-apricot", icon: "M4 3h16v18H4zM13 7l-4 5.5h6L11 17" },
  door_fuse: { many: "Fuse doors", hue: "--hue-apricot", icon: DOOR },
  door_timer: { many: "Timed doors", hue: "--hue-teal", icon: "M12 7v5l3 2M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z" },
  door_key: { many: "Locked doors", hue: "--hue-teal", icon: DOOR },
  board: {
    many: "Compboards",
    hue: "--hue-quality",
    icon: "M6 6h12v12H6zM10 10h4v4h-4zM9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4",
  },
  part: { many: "Parts and slots", hue: "--hue-quality", icon: "M4 4h16v16H4zM8 9h8M8 15h8" },
  blade: { many: "Server blades", hue: "--hue-quality", icon: "M3 8h18v8H3zM7 12h4M17 12v.01" },
  laptop: { many: "Laptops", hue: "--hue-teal", icon: "M5 5h14v10H5zM2 19h20" },
  server: { many: "Data servers", hue: "--hue-teal", icon: "M4 4h16v6H4zM4 14h16v6H4zM8 7v.01M8 17v.01" },
  terminal: { many: "Terminals", hue: "--hue-teal", icon: "M3 4h18v13H3zM8 21h8M12 17v4M7 9l2.5 2L7 13M12 13h4" },
  lever: { many: "Levers", hue: "--hue-sand", icon: "M4 21h16v-5H4zM12 16l5-10M17 6a2 2 0 1 0 1-3.5A2 2 0 0 0 17 6z" },
  safe: { many: "Safes and crates", hue: "--hue-sand", icon: "M4 4h16v16H4zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM7 20v2M17 20v2" },
  loot: { many: "Weapon racks", hue: "--hue-sand", icon: "M3 9h12l6-2v4l-6 1H9l-1 5H4l1-5H3z" },
  bed: { many: "Medical beds", hue: "--hue-rose", icon: "M12 4v16M4 12h16" },
  lift: { many: "Lifts", hue: "--text", icon: "M8 10l4-5 4 5zM8 14l4 5 4-5z", quiet: ["Lift", "Freight lift"] },
  repair: {
    many: "Repair spots",
    hue: "--text-dim",
    icon: "M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.5-.5-.5-2.5z",
    quiet: ["Repair spot"],
  },
  ladder: { many: "Ladders", hue: "--text-dim", icon: "M8 2v20M16 2v20M8 6h8M8 12h8M8 18h8", quiet: ["Ladder"] },
};

export const KINDS = Object.keys(LOOK) as SpotKind[];

export const DOOR_NAME: Record<DoorNeed, string> = {
  blue: "Blue card door",
  red: "Red card door",
  yellow: "Yellow card door",
  fuse: "Fuse door",
  timer: "Timed door",
  key: "Locked door",
};
