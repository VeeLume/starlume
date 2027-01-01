// How My Items files things: the kinds of its left column with their parts,
// armour folded into sets, weapons with their kit. Pure functions over the
// finder's kinds (item type + sub type from the game data).

import type { ItemKindView } from "$lib/bindings";
import type { ItemNode, Node } from "./tree";

/** The kinds, by what they are for. */
export const KIND_GROUPS = [
  { name: "For you", kinds: ["Armour", "Weapons", "Attachments", "Clothing", "Food and drink", "Medical and tools"] },
  {
    name: "For ships",
    kinds: [
      "Shields",
      "Power plants",
      "Coolers",
      "Quantum drives",
      "Radars",
      "Ship weapons",
      "Missiles and mounts",
      "Mining and salvage",
      "Other ship parts",
      "Paints",
    ],
  },
  { name: "The rest", kinds: ["Boxes and racks", "Decor and finds", "Other"] },
] as const;
export type Kind = (typeof KIND_GROUPS)[number]["kinds"][number];
export const KINDS: Kind[] = KIND_GROUPS.flatMap((g) => g.kinds as readonly Kind[]);

const SHIP_PART: Record<string, Kind> = {
  WeaponGun: "Ship weapons",
  Missile: "Missiles and mounts",
  Turret: "Missiles and mounts",
  MissileLauncher: "Missiles and mounts",
  GroundVehicleMissileLauncher: "Missiles and mounts",
  Shield: "Shields",
  PowerPlant: "Power plants",
  Cooler: "Coolers",
  QuantumDrive: "Quantum drives",
  JumpDrive: "Quantum drives",
  Radar: "Radars",
  MiningModifier: "Mining and salvage",
  WeaponMining: "Mining and salvage",
  ToolArm: "Mining and salvage",
  SalvageHead: "Mining and salvage",
  SalvageModifier: "Mining and salvage",
  LifeSupportGenerator: "Other ship parts",
  FlightController: "Other ship parts",
  UtilityTurret: "Other ship parts",
};
/** The kinds of ship part that have a size and a grade worth saying. */
export const COMPONENTS: readonly string[] = ["Shields", "Power plants", "Coolers", "Quantum drives", "Radars"];
export const isShipPart = (kind: string) => (KIND_GROUPS[1].kinds as readonly string[]).includes(kind) && kind !== "Paints";

/** Tools the game files as personal weapons (ParaMed is a "Small" weapon,
 *  like a pistol). */
const TOOL = /ParaMed|Cambio|Multi-Tool|Tractor Beam|Extinguisher|QuikFlare/;

/** The game data's sub type, "" when undefined. */
export const subType = (k: ItemKindView) => (k.sub_type === "UNDEFINED" ? "" : k.sub_type);

/** The kind by the game data alone, for a part that is not in a place. */
export function kindOf(k: ItemKindView): Kind {
  const t = k.item_type;
  const s = subType(k);
  if (t === "WeaponPersonal") return s === "Gadget" || s === "Grenade" || TOOL.test(k.name) ? "Medical and tools" : "Weapons";
  if (t.startsWith("Char_Armor")) return "Armour";
  if (t.startsWith("Char_Clothing")) return "Clothing";
  if (t === "WeaponAttachment") return "Attachments";
  if (["MobiGlas", "RemovableChip", "TractorBeam", "FPS_Consumable"].includes(t)) return "Medical and tools";
  if (t === "Food" || t === "Drink") return "Food and drink";
  if (SHIP_PART[t]) return SHIP_PART[t];
  if (t === "Paints") return "Paints";
  if (["Cargo", "Container", "InventoryContainer"].includes(t)) return "Boxes and racks";
  if (t.startsWith("Flair_") || ["Misc", "Usable", "Char_Flair"].includes(t)) return "Decor and finds";
  return "Other";
}

export const ARMOUR_SLOT: Record<string, string> = {
  Char_Armor_Helmet: "Helmet",
  Char_Armor_Torso: "Core",
  Char_Armor_Arms: "Arms",
  Char_Armor_Legs: "Legs",
  Char_Armor_Backpack: "Backpack",
  Char_Armor_Undersuit: "Undersuit",
};

/** The parts of a kind, in their order; a kind without has none. */
export const PARTS: Partial<Record<Kind, string[]>> = {
  Armour: ["Light", "Medium", "Heavy", "Flight and other"],
  Weapons: ["Pistols", "SMGs", "Rifles", "Shotguns", "Snipers", "LMGs", "Launchers", "Melee"],
  Attachments: ["Optics", "Barrels", "Underbarrel", "Magazines", "Other"],
  Clothing: ["Hats", "Shirts", "Jackets", "Trousers", "Shoes", "Gloves"],
  "Medical and tools": ["Multi-tools", "Tractor beams", "Medical", "Throwables", "Cards and drives", "Other"],
};

const CLOTHING: Record<string, string> = {
  Char_Clothing_Hat: "Hats",
  Char_Clothing_Torso_0: "Shirts",
  Char_Clothing_Torso_1: "Jackets",
  Char_Clothing_Legs: "Trousers",
  Char_Clothing_Feet: "Shoes",
  Char_Clothing_Hands: "Gloves",
};
const ATTACHMENT: Record<string, string> = {
  IronSight: "Optics",
  Barrel: "Barrels",
  BottomAttachment: "Underbarrel",
  Magazine: "Magazines",
};

/** Which part of its kind a thing is, "" for a kind without parts. Of armour
 *  that is its weight; a set has one weight for all its pieces. */
export function partOf(k: ItemKindView, kind: Kind): string {
  const t = k.item_type;
  const s = subType(k);
  const nm = k.name;
  switch (kind) {
    case "Armour": {
      const w = weightOf(k);
      return w === "Other" ? "Flight and other" : w;
    }
    case "Weapons":
      if (s === "Knife") return "Melee";
      if (s === "Small") return "Pistols";
      if (s === "Large" || /Launcher/.test(nm)) return "Launchers";
      if (/Sniper|Crossbow/.test(nm)) return "Snipers";
      if (/Shotgun/.test(nm)) return "Shotguns";
      if (/LMG/.test(nm)) return "LMGs";
      if (/SMG/.test(nm)) return "SMGs";
      return "Rifles";
    case "Clothing":
      return CLOTHING[t] ?? "Jackets";
    case "Attachments":
      return ATTACHMENT[s] ?? "Other";
    case "Medical and tools":
      if (/Multi-Tool/.test(nm)) return "Multi-tools";
      if (/Tractor/.test(nm) || t === "TractorBeam") return "Tractor beams";
      if (t === "FPS_Consumable" || /ParaMed|Cambio|Medical/.test(nm)) return "Medical";
      if (s === "Grenade" || /QuikFlare/.test(nm)) return "Throwables";
      if (t === "RemovableChip") return "Cards and drives";
      return "Other";
    default:
      return "";
  }
}

/** A resource in cargo boxes, measured in SCU (vs hand-gathered pieces). */
export const isBulk = (n: ItemNode) => n.item.kind.item_type === "Cargo";

// ── Armour ──────────────────────────────────────────────────────────────────

export type Weight = "Light" | "Medium" | "Heavy" | "Other";

/** Armour weight class from the game data's sub type. */
export function weightOf(k: ItemKindView): Weight {
  const s = subType(k);
  if (s === "Light" || s === "Medium" || s === "Heavy") return s;
  return s === "LightArmor" ? "Light" : "Other";
}

/** "Geist Armor Core Golden Blossom" → "Geist Golden Blossom": the set a
 *  piece belongs to by its name, for pieces the game data gave no set. */
export const setName = (name: string) =>
  name
    .replace(/\b(Helmet|Core|Arms|Legs|Backpack|Undersuit|Armor)\b/g, "")
    .replace(/\s+/g, " ")
    .trim();

/** What makes a set full when the game data doesn't say. */
export const FULL_SET = ["Helmet", "Core", "Arms", "Legs"];

export interface ArmourSet {
  /** Unique; names are not (a variant can share its set's name). */
  key: string;
  name: string;
  items: ItemNode[];
  weight: Weight;
  /** Piece → count. */
  have: Map<string, number>;
  /** The pieces that make it full: what the set has in the game data, a
   *  backpack aside (a flight suit: helmet and suit). */
  full: string[];
  /** Of those, the pieces owned. */
  got: number;
}

/** All its pieces owned. A set of one piece (a helmet sold alone) is just
 *  that piece, never a "full set". */
export const isFull = (s: ArmourSet) => s.full.length > 1 && s.got === s.full.length;

/** The armour sets among a list of pieces, grouped by the game data's set
 *  (see mod-items `sets.rs`). A set's weight is its core, arms and legs'
 *  most common class. Largest sets first. */
export function armourSets(list: ItemNode[]): ArmourSet[] {
  const m = new Map<string, ItemNode[]>();
  for (const n of list) {
    const k = n.item.set?.key ?? `name:${setName(n.item.kind.name)}`;
    const l = m.get(k);
    if (l) l.push(n);
    else m.set(k, [n]);
  }
  return [...m.entries()]
    .map(([key, items]) => {
      const set = items[0].item.set;
      const body = items.filter((n) =>
        ["Char_Armor_Torso", "Char_Armor_Arms", "Char_Armor_Legs"].includes(n.item.kind.item_type),
      );
      const weights = (body.length ? body : items).map((n) => weightOf(n.item.kind));
      const count = (w: Weight) => weights.filter((x) => x === w).length;
      const weight = [...weights].sort((a, b) => count(b) - count(a))[0];
      const have = new Map<string, number>();
      for (const n of items) {
        const p = ARMOUR_SLOT[n.item.kind.item_type];
        if (p) have.set(p, (have.get(p) ?? 0) + n.item.stack);
      }
      const pieces = set?.pieces.filter((p) => p !== "Backpack");
      const full = pieces?.length ? pieces : FULL_SET;
      const name = set?.name ?? setName(items[0].item.kind.name);
      return { key, name, items, weight, have, full, got: full.filter((p) => have.has(p)).length };
    })
    .sort((a, b) => b.items.length - a.items.length || a.name.localeCompare(b.name));
}

// ── Weapon kit ──────────────────────────────────────────────────────────────

/** Where on a weapon, as one reads them. */
export const SLOTS = ["Optic", "Barrel", "Underbarrel", "Utility", "Magazine"] as const;
export type Slot = (typeof SLOTS)[number];
const SLOT_OF: Record<string, Slot> = { IronSight: "Optic", Barrel: "Barrel", BottomAttachment: "Underbarrel", Magazine: "Magazine" };

/** `stock`: came with it; `added`: not in its stock loadout; `fitted`: stock
 *  unknown (a looted weapon has no stock loadout of its own). */
export type KitState = "stock" | "added" | "fitted";
export interface KitPart {
  part: ItemNode;
  slot: Slot;
  state: KitState;
}

/** A weapon's attachments in the order of `SLOTS`, each marked against its
 *  stock loadout. */
export function kitOf(weapon: Node): KitPart[] {
  if (weapon.type !== "item") return [];
  const stock = weapon.item.stock;
  const pool = stock ? stock.flatMap((s) => (s.item ? [s.item.guid] : [])) : null;
  return weapon.kids
    .filter((k): k is ItemNode => k.type === "item" && k.item.kind.item_type === "WeaponAttachment")
    .map((part) => {
      const slot = SLOT_OF[subType(part.item.kind)] ?? "Utility";
      let state: KitState = "fitted";
      if (pool) {
        const i = pool.indexOf(part.item.kind.guid);
        if (i >= 0) {
          pool.splice(i, 1);
          state = "stock";
        } else state = "added";
      }
      return { part, slot, state };
    })
    .sort((a, b) => SLOTS.indexOf(a.slot) - SLOTS.indexOf(b.slot));
}

/** Kitted: anything added to stock; without stock data, anything beyond a
 *  magazine. */
export const isKitted = (weapon: Node) =>
  kitOf(weapon).some((k) => k.state === "added" || (k.state === "fitted" && k.slot !== "Magazine"));

/** "Myers (4x Telescopic)" → "Myers 4x"; other trailing parentheses dropped
 *  (the full name goes in the tooltip). */
export const shortPartName = (name: string) =>
  name.replace(/\s*\((\d+x)[^)]*\)/, " $1").replace(/\s*\([^)]*\)$/, "");
