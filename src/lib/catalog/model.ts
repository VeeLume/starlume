// What every page that shows catalog items says of them: which shelf an item
// stands on, whether a search finds it, and the words for prices, chances and
// times. Pure; the icons and hues are in look.ts, the Items page's own part in
// browse.ts. The items come from `catalog_items` with their families already
// named (svc-data `catalog.rs`).

import type { CatalogBoxNameView, CatalogItemView, CatalogSource } from "$lib/bindings";

export type Scope = "Ship parts" | "Armour" | "Weapons and attachments" | "Clothing and supplies";

export interface Shelf {
  name: string;
  /** One item of it: the opened item's subtitle. */
  one: string;
  scope: Scope;
}

const shelf = (scope: Scope, name: string, one: string): Shelf => ({ scope, name, one });
const TRACTOR = shelf("Ship parts", "Tractor beams", "Tractor beam");

/** Item type → shelf, in the order the shelves stand. */
const SHELVES: Record<string, Shelf> = {
  Shield: shelf("Ship parts", "Shields", "Shield"),
  PowerPlant: shelf("Ship parts", "Power plants", "Power plant"),
  Cooler: shelf("Ship parts", "Coolers", "Cooler"),
  QuantumDrive: shelf("Ship parts", "Quantum drives", "Quantum drive"),
  JumpDrive: shelf("Ship parts", "Jump drives", "Jump drive"),
  Radar: shelf("Ship parts", "Radars", "Radar"),
  WeaponGun: shelf("Ship parts", "Ship weapons", "Ship weapon"),
  Turret: shelf("Ship parts", "Gimbals and turrets", "Weapon mount"),
  Missile: shelf("Ship parts", "Missiles and torpedoes", "Missile"),
  MissileLauncher: shelf("Ship parts", "Missile racks", "Missile rack"),
  Bomb: shelf("Ship parts", "Bombs", "Bomb"),
  WeaponMining: shelf("Ship parts", "Mining lasers", "Mining laser"),
  MiningModifier: shelf("Ship parts", "Mining modules", "Mining module"),
  TractorBeam: TRACTOR,
  SalvageHead: TRACTOR,
  SalvageModifier: shelf("Ship parts", "Salvage modules", "Salvage module"),
  Char_Armor_Helmet: shelf("Armour", "Helmets", "Helmet"),
  Char_Armor_Torso: shelf("Armour", "Cores", "Core armour"),
  Char_Armor_Arms: shelf("Armour", "Arms", "Arm armour"),
  Char_Armor_Legs: shelf("Armour", "Legs", "Leg armour"),
  Char_Armor_Backpack: shelf("Armour", "Backpacks", "Backpack"),
  Char_Armor_Undersuit: shelf("Armour", "Undersuits", "Undersuit"),
  WeaponPersonal: shelf("Weapons and attachments", "Personal weapons", "Personal weapon"),
  WeaponAttachment: shelf("Weapons and attachments", "Attachments and magazines", "Attachment"),
  Gadget: shelf("Weapons and attachments", "Mining gadgets", "Mining gadget"),
  Char_Clothing_Hat: shelf("Clothing and supplies", "Hats", "Hat"),
  Char_Accessory_Eyes: shelf("Clothing and supplies", "Glasses and goggles", "Eyewear"),
  Char_Clothing_Torso_0: shelf("Clothing and supplies", "Shirts", "Shirt"),
  Char_Clothing_Torso_1: shelf("Clothing and supplies", "Jackets", "Jacket"),
  Char_Clothing_Hands: shelf("Clothing and supplies", "Gloves", "Gloves"),
  Char_Clothing_Legs: shelf("Clothing and supplies", "Trousers", "Trousers"),
  Char_Clothing_Feet: shelf("Clothing and supplies", "Shoes", "Shoes"),
  Food: shelf("Clothing and supplies", "Food", "Food"),
  Drink: shelf("Clothing and supplies", "Drinks", "Drink"),
  FPS_Consumable: shelf("Clothing and supplies", "Medical and tools", "Consumable"),
};

const OTHER = shelf("Clothing and supplies", "Other", "Item");
/** The shelves' names, in their order. */
export const shelfNames = () => [...new Set(Object.values(SHELVES).map((s) => s.name))];
export const shelfOf = (itemType: string): Shelf => SHELVES[itemType] ?? OTHER;

/** The sources, in the order a row shows them. */
export const SOURCES: CatalogSource[] = ["shop", "market", "craft", "reward", "loot", "ship"];
export const SOURCE_NAME: Record<CatalogSource, string> = {
  shop: "Shops",
  market: "Player market",
  craft: "Crafting",
  reward: "Mission rewards",
  loot: "Loot",
  ship: "Mission ships",
};
/** The filter for what nothing is known to give. */
export const UNKNOWN = "none";

// ── Search ──────────────────────────────────────────────────────────────────

/** An item with what the page asks of it, worked out once per load. */
export interface Shelved {
  item: CatalogItemView;
  key: string;
  shelf: Shelf;
  /** Everything the search looks at, spaced and lowercase. */
  text: string;
}

/** What a figure is of, "20% reduction": no word to find an item by, and "red"
 *  is in it. */
const NUMBERS = /reduction$|SCU$|^storage$/;

export function shelve(items: CatalogItemView[]): Shelved[] {
  return items.map((item) => {
    const s = shelfOf(item.itemType);
    const grade = item.grade >= 1 && item.grade <= 4 ? `grade-${"abcd"[item.grade - 1]}` : "";
    return {
      item,
      key: item.guids[0],
      shelf: s,
      text: ` ${[item.name, item.maker, s.name, s.one, item.stat, NUMBERS.test(item.note ?? "") ? "" : item.note, grade].filter(Boolean).join(" ").toLowerCase()} `,
    };
  });
}

/** What you typed, as the words an item has to have. "grade a" is one. */
export const wordsOf = (q: string) =>
  q
    .toLowerCase()
    .replace(/\bgrade ([a-d])\b/g, "grade-$1")
    .split(/\s+/)
    .filter(Boolean);

/** Every word is in it; a size ("s1") as a word of its own, so not in "s10". */
export const found = (x: Shelved, words: string[]) => words.every((w) => x.text.includes(/^s\d+$/.test(w) ? ` ${w} ` : w));

export const hasSource = (x: Shelved, source: string) =>
  source === UNKNOWN ? !x.item.sources.length : source ? x.item.sources.includes(source as CatalogSource) : x.item.sources.length > 0;

// ── Text ────────────────────────────────────────────────────────────────────

export const fmtN = (n: number) => Math.round(n).toLocaleString("en-US");
export const plural = (n: number, one: string, many = `${one}s`) => `${fmtN(n)} ${n === 1 ? one : many}`;

/** A chance as the loot tables give it: one decimal where it has one, so
 *  0.4% isn't 0%. */
export const fmtChance = (chance: number) => `${percent(chance)}%`;

const percent = (chance: number) => (chance > 0 && chance < 0.0005 ? "<0.1" : (chance * 100).toFixed(1).replace(/\.0$/, ""));

/** The chances of one kind of site: one figure, or from its worst place to
 *  its best. */
export const fmtChances = (low: number, high: number) =>
  percent(low) === percent(high) ? fmtChance(high) : `${percent(low)} to ${fmtChance(high)}`;

/** What a loot container is called. */
export const boxName = (b: CatalogBoxNameView) => b.name ?? (b.body ? "On a body" : "Container");

/** The places of a site at one planet or moon: their names, and how many
 *  have none of their own. */
export function spotNames(names: string[], unmarked: number): string {
  if (!names.length) return plural(unmarked, "place");
  return names.join(", ") + (unmarked ? `, and ${fmtN(unmarked)} without a number` : "");
}

/** How long a craft runs, to the second as Crafting has it: "45 s",
 *  "1 min 30 s", "1 h 30 min". */
export function fmtCraft(seconds: number): string {
  const s = Math.round(seconds);
  const parts: [number, string][] = [
    [Math.floor(s / 3600), "h"],
    [Math.floor((s % 3600) / 60), "min"],
    [s % 60, "s"],
  ];
  return parts
    .filter(([n]) => n)
    .map(([n, unit]) => `${n} ${unit}`)
    .join(" ");
}
