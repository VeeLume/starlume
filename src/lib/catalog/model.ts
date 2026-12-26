// The Items page's model: which shelf an item stands on, what the search and
// the source filter leave, and the rows that makes with colourways folded
// into one. Pure; the icons and hues are in look.ts. The items come from
// `catalog_items` with their families already named (svc-data `catalog.rs`).

import type { CatalogBoxView, CatalogItemView, CatalogSource } from "$lib/bindings";

export const SCOPES = ["Ship parts", "Armour", "Weapons and attachments", "Clothing and supplies"] as const;
export type Scope = (typeof SCOPES)[number];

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
export const shelfOf = (itemType: string): Shelf => SHELVES[itemType] ?? OTHER;

const ORDER = new Map([...new Set(Object.values(SHELVES).map((s) => s.name)), OTHER.name].map((n, i) => [n, i]));
export const shelfOrder = (name: string) => ORDER.get(name) ?? ORDER.size;
/** The shelves of a scope, in order. */
export const shelvesOf = (scope: string) => [...new Map(Object.values(SHELVES).map((s) => [s.name, s])).values()].filter((s) => s.scope === scope);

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

export const sourcesText = (sources: CatalogSource[]) =>
  sources.length ? SOURCES.filter((s) => sources.includes(s)).map((s) => SOURCE_NAME[s]).join(", ") : "No known source";

// ── Search ──────────────────────────────────────────────────────────────────

/** An item with what the page asks of it, worked out once per load. */
export interface Shelved {
  item: CatalogItemView;
  key: string;
  shelf: Shelf;
  /** Everything the search looks at, spaced and lowercase. */
  text: string;
  /** The stat's number, to order sizes. */
  size: number;
}

export function shelve(items: CatalogItemView[]): Shelved[] {
  return items.map((item) => {
    const s = shelfOf(item.itemType);
    const grade = item.grade >= 1 && item.grade <= 4 ? `grade-${"abcd"[item.grade - 1]}` : "";
    return {
      item,
      key: item.guids[0],
      shelf: s,
      text: ` ${[item.name, item.maker, s.name, s.one, item.stat, item.note, grade].filter(Boolean).join(" ").toLowerCase()} `,
      size: Number(/^S(\d+)$/.exec(item.stat ?? "")?.[1] ?? 0),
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

export interface Query {
  words: string[];
  scope: string;
  shelf: string;
  /** A source, `UNKNOWN`, or "" for everything with a source. */
  source: string;
}

export const inScope = (x: Shelved, q: Pick<Query, "scope" | "shelf">) => (!q.scope || x.shelf.scope === q.scope) && (!q.shelf || x.shelf.name === q.shelf);

export const hasSource = (x: Shelved, source: string) =>
  source === UNKNOWN ? !x.item.sources.length : source ? x.item.sources.includes(source as CatalogSource) : x.item.sources.length > 0;

// ── Rows ────────────────────────────────────────────────────────────────────

export interface Price {
  amount: number;
  /** The player market's average, not a shop's price. */
  asked: boolean;
}

export interface CatalogRow {
  /** The item's GUID, or `family:` and the family's. */
  key: string;
  title: string;
  kind: "item" | "family" | "member";
  shelf: Shelf;
  /** The item, or the family's first member for what they share. */
  item: CatalogItemView;
  /** A family's shown members; one otherwise. */
  members: Shelved[];
  sources: CatalogSource[];
  price: Price | null;
  held: number;
  open: boolean;
}

const priceOf = (x: Shelved): Price | null => (x.item.price == null ? null : { amount: x.item.price, asked: x.item.asked });

/** The cheapest shop's, else the cheapest the player market asks. */
function lowest(members: Shelved[]): Price | null {
  let best: Price | null = null;
  for (const m of members) {
    const p = priceOf(m);
    if (p && (!best || (best.asked && !p.asked) || (best.asked === p.asked && p.amount < best.amount))) best = p;
  }
  return best;
}

export const familyKey = (family: string) => `family:${family}`;

/** The list's rows in order: shelf by shelf, a family's members under it
 *  while it is open. A family with one member left is that item. */
export function rowsOf(shown: Shelved[], isOpen: (key: string) => boolean, heldOf: (guids: string[]) => number): CatalogRow[] {
  const families = new Map<string, Shelved[]>();
  for (const x of shown) {
    const l = families.get(x.item.family);
    if (l) l.push(x);
    else families.set(x.item.family, [x]);
  }
  const held = (x: Shelved) => heldOf(x.item.guids);
  const single = (x: Shelved, kind: "item" | "member"): CatalogRow => ({
    key: x.key,
    title: kind === "member" ? (x.item.label ?? "Standard") : x.item.name,
    kind,
    shelf: x.shelf,
    item: x.item,
    members: [x],
    sources: x.item.sources,
    price: priceOf(x),
    held: held(x),
    open: false,
  });
  const heads = [...families.values()].map((members) => {
    if (members.length === 1) return { row: single(members[0], "item"), size: members[0].size };
    members.sort((a, b) => Number(!!a.item.label) - Number(!!b.item.label) || (a.item.label ?? "").localeCompare(b.item.label ?? ""));
    const key = familyKey(members[0].item.family);
    const has = new Set(members.flatMap((m) => m.item.sources));
    const row: CatalogRow = {
      key,
      title: members[0].item.familyName,
      kind: "family",
      shelf: members[0].shelf,
      item: members[0].item,
      members,
      sources: SOURCES.filter((s) => has.has(s)),
      price: lowest(members),
      held: members.reduce((n, m) => n + held(m), 0),
      open: isOpen(key),
    };
    return { row, size: members[0].size };
  });
  heads.sort((a, b) => shelfOrder(a.row.shelf.name) - shelfOrder(b.row.shelf.name) || a.size - b.size || a.row.title.localeCompare(b.row.title));
  return heads.flatMap(({ row }) => (row.open ? [row, ...row.members.map((m) => single(m, "member"))] : [row]));
}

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
export const boxName = (b: CatalogBoxView) => b.name ?? (b.body ? "On a body" : "Container");

const boxes = (b: CatalogBoxView, n: number) => (b.body ? plural(n, "body", "bodies") : plural(n, "box", "boxes"));

/** Every spot has its box; elsewhere they share the spots with other things. */
const fixed = (b: CatalogBoxView) => Math.abs(b.boxes - b.spots) < 0.01;

/** Where one can be, over all the places of the site. */
export const spotCount = (b: CatalogBoxView) => (fixed(b) ? boxes(b, b.spots) : plural(b.spots, "spot"));

/** How many stand at one of the site's places at a time: "about 3 boxes
 *  each". An estimate, so it says so, unless every spot has its box. */
export function boxCount(b: CatalogBoxView, sitePlaces: number): string {
  if (fixed(b) && sitePlaces === 1) return boxes(b, b.spots);
  const each = b.boxes / Math.max(1, b.places);
  const text = each < 0.75 ? `under ${boxes(b, 1)}` : `about ${boxes(b, Math.round(each))}`;
  return sitePlaces > 1 ? `${text} each` : text;
}

/** Whether a kind of box has an estimate to show beside its spots. */
export const isEstimate = (b: CatalogBoxView) => !fixed(b);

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
