// An icon and a hue per kind. Hues say what kind of thing something is and
// never mark it clickable (design direction, 2026-10-15).

import { Box, Crosshair, Orbit, Pickaxe, Puzzle, Radar, Shield, ShieldHalf, Shirt, Snowflake, Swords, Zap } from "lucide-svelte";

export interface Look {
  icon: typeof Box;
  hue: string;
}

const LOOK: Record<string, Look> = {
  Weapons: { icon: Crosshair, hue: "var(--hue-apricot)" },
  Attachments: { icon: Puzzle, hue: "var(--hue-sand)" },
  Armour: { icon: Shield, hue: "var(--hue-sky)" },
  Clothing: { icon: Shirt, hue: "var(--hue-rose)" },
  "Ship weapons": { icon: Swords, hue: "var(--hue-rose)" },
  Coolers: { icon: Snowflake, hue: "var(--hue-teal)" },
  "Power plants": { icon: Zap, hue: "var(--hue-teal)" },
  Shields: { icon: ShieldHalf, hue: "var(--hue-teal)" },
  "Quantum drives": { icon: Orbit, hue: "var(--hue-teal)" },
  Radars: { icon: Radar, hue: "var(--hue-teal)" },
  "Mining and salvage": { icon: Pickaxe, hue: "var(--hue-sand)" },
};

export const lookOf = (kind: string): Look => LOOK[kind] ?? { icon: Box, hue: "var(--hue-sand)" };
