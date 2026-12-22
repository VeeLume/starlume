// The Items page's icons and hues: per shelf (what kind of thing it is) and
// per source (where it comes from). Hues never mark something clickable.

import {
  Backpack,
  Box,
  Crosshair,
  CupSoda,
  Footprints,
  Glasses,
  Hammer,
  Hand,
  HardHat,
  Medal,
  Orbit,
  Package,
  Pickaxe,
  Pill,
  Puzzle,
  Radar,
  Recycle,
  Rocket,
  Shield,
  ShieldHalf,
  Shirt,
  Snowflake,
  Store,
  Swords,
  Users,
  Utensils,
  Zap,
} from "lucide-svelte";
import type { CatalogSource } from "$lib/bindings";

export interface Look {
  icon: typeof Box;
  hue: string;
}

const TEAL = "var(--hue-teal)";
const ROSE = "var(--hue-rose)";
const SKY = "var(--hue-sky)";
const SAND = "var(--hue-sand)";
const APRICOT = "var(--hue-apricot)";

const LOOK: Record<string, Look> = {
  "Ship parts": { icon: Zap, hue: TEAL },
  Armour: { icon: Shield, hue: SKY },
  "Weapons and attachments": { icon: Crosshair, hue: APRICOT },
  "Clothing and supplies": { icon: Shirt, hue: ROSE },

  Shields: { icon: ShieldHalf, hue: TEAL },
  "Power plants": { icon: Zap, hue: TEAL },
  Coolers: { icon: Snowflake, hue: TEAL },
  "Quantum drives": { icon: Orbit, hue: TEAL },
  "Jump drives": { icon: Orbit, hue: TEAL },
  Radars: { icon: Radar, hue: TEAL },
  "Ship weapons": { icon: Swords, hue: ROSE },
  "Gimbals and turrets": { icon: Swords, hue: ROSE },
  "Missiles and torpedoes": { icon: Rocket, hue: ROSE },
  "Missile racks": { icon: Rocket, hue: ROSE },
  Bombs: { icon: Rocket, hue: ROSE },
  "Mining lasers": { icon: Pickaxe, hue: SAND },
  "Mining modules": { icon: Pickaxe, hue: SAND },
  "Tractor beams": { icon: Hand, hue: SAND },
  "Salvage modules": { icon: Recycle, hue: SAND },
  Helmets: { icon: HardHat, hue: SKY },
  Cores: { icon: Shield, hue: SKY },
  Arms: { icon: Shield, hue: SKY },
  Legs: { icon: Shield, hue: SKY },
  Backpacks: { icon: Backpack, hue: SKY },
  Undersuits: { icon: Shirt, hue: SKY },
  "Personal weapons": { icon: Crosshair, hue: APRICOT },
  "Attachments and magazines": { icon: Puzzle, hue: SAND },
  "Mining gadgets": { icon: Pickaxe, hue: SAND },
  Hats: { icon: HardHat, hue: ROSE },
  "Glasses and goggles": { icon: Glasses, hue: ROSE },
  Shirts: { icon: Shirt, hue: ROSE },
  Jackets: { icon: Shirt, hue: ROSE },
  Gloves: { icon: Hand, hue: ROSE },
  Trousers: { icon: Shirt, hue: ROSE },
  Shoes: { icon: Footprints, hue: ROSE },
  Food: { icon: Utensils, hue: TEAL },
  Drinks: { icon: CupSoda, hue: TEAL },
  "Medical and tools": { icon: Pill, hue: TEAL },
};

const OTHER: Look = { icon: Box, hue: "var(--text-dim)" };
/** A shelf's look, or a scope's. */
export const lookOf = (name: string): Look => LOOK[name] ?? OTHER;

export const SOURCE_LOOK: Record<CatalogSource, Look> = {
  shop: { icon: Store, hue: SKY },
  market: { icon: Users, hue: TEAL },
  craft: { icon: Hammer, hue: ROSE },
  reward: { icon: Medal, hue: SAND },
  loot: { icon: Package, hue: APRICOT },
  ship: { icon: Rocket, hue: APRICOT },
};
