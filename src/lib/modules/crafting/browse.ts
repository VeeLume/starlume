// What the Crafting page lists: every blueprint as items by kind, and how close
// each one is to being crafted. An armour set is one item with its pieces, and
// an item's colours are one row. Pure. Design: Firefly note 'Crafting design
// direction', passes 1 A and 3.

import type { BlueprintRowView, MissionEntryView } from "$lib/bindings";
import { blueprintChance, factionOf, ladderOf, nameOf, ownRequirement, reasonText, standingOf, windowText, type Standing, type You } from "$lib/missions";
import { classText, enoughFor, lacking, type Stock } from "./model";

// ── Where a blueprint stands ──────────────────────────────────────────────

export const KINDS = [
  "Weapons",
  "Attachments",
  "Armour",
  "Clothing",
  "Ship weapons",
  "Coolers",
  "Power plants",
  "Shields",
  "Quantum drives",
  "Radars",
  "Mining and salvage",
  "Other",
];
/** The parts a kind falls into: classes of weapons, weights of armour, sizes
 *  of ship parts. In this order wherever they stand. */
const PARTS = [
  ...["Pistols", "SMGs", "Rifles", "Shotguns", "Snipers", "LMGs", "Launchers", "Melee"],
  ...["Light", "Medium", "Heavy", "Flight and other"],
  ...[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => `Size ${n}`),
  ...["Mining lasers", "Mining modules", "Gadgets", "Ore pods", "Tractor beams", "Salvage heads", "Salvage modules"],
  ...["Fuel nozzles", "Everything else"],
];
const SINGLE: Record<string, string> = {
  ...{ Pistols: "Pistol", SMGs: "SMG", Rifles: "Rifle", Shotguns: "Shotgun", Snipers: "Sniper rifle", LMGs: "LMG", Launchers: "Launcher" },
  ...{ "Mining lasers": "Mining laser", "Mining modules": "Mining module", Gadgets: "Gadget", "Ore pods": "Ore pod" },
  ...{ "Tractor beams": "Tractor beam", "Salvage heads": "Salvage head", "Salvage modules": "Salvage module", "Fuel nozzles": "Fuel nozzle" },
  ...{ Attachments: "Attachment", "Everything else": "" },
};
export const CLASSES = ["Military", "Stealth", "Competition", "Civilian", "Industrial"];
export const PIECES = ["Helmet", "Core", "Arms", "Legs", "Backpack", "Undersuit"];

const COMPONENTS: Record<string, string> = { Cooler: "Coolers", PowerPlant: "Power plants", Shield: "Shields", QuantumDrive: "Quantum drives", Radar: "Radars" };
const MINING: Record<string, string> = {
  WeaponMining: "Mining lasers",
  MiningModifier: "Mining modules",
  Gadget: "Gadgets",
  Container: "Ore pods",
  TractorBeam: "Tractor beams",
  SalvageHead: "Salvage heads",
  SalvageModifier: "Salvage modules",
};
const ARMOUR: Record<string, string> = {
  Char_Armor_Helmet: "Helmet",
  Char_Armor_Torso: "Core",
  Char_Armor_Arms: "Arms",
  Char_Armor_Legs: "Legs",
  Char_Armor_Backpack: "Backpack",
  Char_Armor_Undersuit: "Undersuit",
};

/** A personal weapon's class. The game's subtype is only Small / Medium /
 *  Large, so the rest reads the name, as My Items does. */
function weaponClass(subType: string, name: string): string {
  if (subType === "Knife") return "Melee";
  if (subType === "Small") return "Pistols";
  if (subType === "Large" || /Launcher/.test(name)) return "Launchers";
  if (/Sniper|Crossbow/.test(name)) return "Snipers";
  if (/Shotgun/.test(name)) return "Shotguns";
  if (/LMG/.test(name)) return "LMGs";
  if (/SMG/.test(name)) return "SMGs";
  return "Rifles";
}

export interface Shelf {
  kind: string;
  /** "" where the kind has no parts. */
  part: string;
  /** The armour piece it is, else "". */
  piece: string;
}

export function shelfOf(b: { itemType: string; subType: string; size: number; name: string }): Shelf {
  const t = b.itemType;
  const at = (kind: string, part = "", piece = ""): Shelf => ({ kind, part, piece });
  // The handheld tractor beam is a tool the game files under weapons.
  if (t === "WeaponPersonal") return b.subType === "Gadget" ? at("Mining and salvage", "Tractor beams") : at("Weapons", weaponClass(b.subType, b.name));
  if (ARMOUR[t]) {
    const weight = b.subType === "LightArmor" ? "Light" : b.subType;
    return at("Armour", ["Light", "Medium", "Heavy"].includes(weight) ? weight : "Flight and other", ARMOUR[t]);
  }
  if (t.startsWith("Char_Clothing")) return at("Clothing");
  if (t === "WeaponAttachment") return at("Attachments");
  if (t === "WeaponGun") return at("Ship weapons", `Size ${b.size}`);
  if (COMPONENTS[t]) return at(COMPONENTS[t], `Size ${b.size}`);
  if (MINING[t]) return at("Mining and salvage", MINING[t]);
  return at("Other", t === "DockingCollar" ? "Fuel nozzles" : "Everything else");
}

// ── Items ─────────────────────────────────────────────────────────────────

/** One recipe and the blueprints that share it: an item in its colours. */
export interface Family {
  key: string;
  title: string;
  shelf: Shelf;
  /** The plain one first. */
  variants: BlueprintRowView[];
}

/** A row of the list. */
export interface CraftItem {
  /** What `?sel=` names. */
  key: string;
  title: string;
  kind: string;
  part: string;
  /** An armour set, with a family or more for each piece. */
  set: boolean;
  families: Family[];
  pieces: { name: string; families: Family[] }[];
  blueprints: number;
  colours: number;
  materials: Set<string>;
  /** Military, Civilian and so on, for a ship part. */
  class: string;
  /** What the search looks in, without the missions. */
  text: string;
}

/** "Antium Core" -> "Antium": the set a piece belongs to, by its name (the
 *  blueprint data has no set id). */
export const setNameOf = (title: string) =>
  title.replace(/\s+(Helmet|Core|Arms|Legs|Backpack|Undersuit|Armor|Armour)\b.*$/, "").trim() || title;

/** What sets a blueprint apart from the others of its item. Some armour has
 *  its colour only in the family's name. */
export const colourOf = (f: Family, v: BlueprintRowView): string =>
  v.variant ??
  f.title.match(/\b(?:Helmet|Core|Arms|Legs|Backpack|Undersuit|Armor|Armour)\s+(.+)$/)?.[1] ??
  (f.shelf.kind === "Armour" ? "Base" : "Standard");

/** Who makes it; the game calls some makers "Unknown". */
export const makerOf = (r: BlueprintRowView) => (r.manufacturer === "Unknown" ? "" : (r.manufacturer ?? ""));

/** The game names a few records it never meant to show by their file. */
const named = (r: BlueprintRowView) => !/^BP_|PLACEHOLDER|UNINITIALIZED/.test(r.familyName);

/** Blueprints folded by family, the plain variant first, then by label. */
function foldFamilies(rows: BlueprintRowView[]): Family[] {
  const by = new Map<string, BlueprintRowView[]>();
  for (const r of rows) {
    if (!named(r)) continue;
    const list = by.get(r.family);
    if (list) list.push(r);
    else by.set(r.family, [r]);
  }
  return [...by].map(([key, list]) => {
    const variants = list.sort((a, b) => (a.variant ?? "").localeCompare(b.variant ?? ""));
    return { key, title: variants[0].familyName, shelf: shelfOf(variants[0]), variants };
  });
}

/** The catalog as the page lists it. `codes`: a maker's short name, which the
 *  search knows too. */
export function itemsOf(rows: BlueprintRowView[], codes: Map<string, string> = new Map()): CraftItem[] {
  const groups = new Map<string, Family[]>();
  for (const f of foldFamilies(rows)) {
    const key = f.shelf.kind === "Armour" ? `set:${setNameOf(f.title)}` : f.key;
    const list = groups.get(key);
    if (list) list.push(f);
    else groups.set(key, [f]);
  }
  return [...groups].map(([key, list]) => {
    const set = list[0].shelf.kind === "Armour";
    const families = list.sort((a, b) => PIECES.indexOf(a.shelf.piece) - PIECES.indexOf(b.shelf.piece));
    const variants = families.flatMap((f) => f.variants);
    // The body's weight is the set's: helmets and packs often have none.
    const body = families.find((f) => ["Core", "Arms", "Legs"].includes(f.shelf.piece)) ?? families[0];
    const title = set ? setNameOf(families[0].title) : families[0].title;
    const { kind, part } = body.shelf;
    const materials = new Set(variants.flatMap((v) => v.materials.map((m) => m.name)));
    return {
      key,
      title,
      kind,
      part,
      set,
      families,
      pieces: set ? [...new Set(families.map((f) => f.shelf.piece))].map((name) => ({ name, families: families.filter((f) => f.shelf.piece === name) })) : [],
      blueprints: variants.length,
      colours: new Set(families.flatMap((f) => f.variants.map((v) => colourOf(f, v)))).size,
      materials,
      class: variants[0].class ?? "",
      text: [
        ...[title, kind, part, ...families.map((f) => f.title), ...variants.map((v) => v.name), ...materials],
        ...new Set(variants.flatMap((v) => [v.manufacturer, codes.get(v.manufacturer ?? ""), classText(v)])),
      ]
        .join("\n")
        .toLowerCase(),
    };
  });
}

/** What an item is, in a word or two: "Rifle", "Size 2", "Heavy armour". */
export function partText(item: { kind: string; part: string; set: boolean }): string {
  if (item.set) return item.part === "Flight and other" ? "Flight gear" : `${item.part} armour`;
  const word = item.part || item.kind;
  return SINGLE[word] ?? word;
}

/** The page's rows as a search elsewhere needs them: what `?sel=` opens, by
 *  the names of all that is in it. */
export function recipesOf(rows: BlueprintRowView[]): { key: string; title: string; kind: string; names: string }[] {
  return itemsOf(rows).map((i) => ({
    key: i.key,
    title: i.title,
    kind: i.set ? "Armour set" : i.part.startsWith("Size") || !partText(i) ? i.kind : partText(i),
    names: i.families.flatMap((f) => [f.title, ...f.variants.map((v) => v.name)]).join("\n"),
  }));
}

/** A set's colours by its pieces: "Base" first, then by name; a cell is null
 *  where that piece does not come in the colour. */
export function colourGrid(item: CraftItem): { name: string; cells: (BlueprintRowView | null)[] }[] {
  const names = [...new Set(item.families.flatMap((f) => f.variants.map((v) => colourOf(f, v))))];
  names.sort((a, b) => Number(b === "Base") - Number(a === "Base") || a.localeCompare(b));
  return names.map((name) => ({
    name,
    cells: item.pieces.map((p) => p.families.flatMap((f) => f.variants.filter((v) => colourOf(f, v) === name))[0] ?? null),
  }));
}

// ── The missions that give a blueprint ────────────────────────────────────

/** A mission that gives a blueprint; the best of its versions for you. */
export interface Way {
  mission: string;
  title: string;
  faction: string;
  /** Null until your standing is read. */
  standing: Standing | "event" | null;
  /** What stands in the way, or that nothing does. */
  note: string;
  /** The chance a run gives it, 0 to 1. */
  chance: number;
}
/** The nearest first. */
const NEAR: Way["standing"][] = [null, "open", "higher", "faction", "after", "event", "outgrown", "closed", "done"];

/** Each blueprint's missions, those you can take first, then by chance. */
export function waysOf(missions: MissionEntryView[], you: You | null, owns: (guid: string) => boolean): Map<string, Way[]> {
  const by = new Map<string, Map<string, Way>>();
  const nearer = (a: Way, b: Way) => NEAR.indexOf(a.standing) - NEAR.indexOf(b.standing) || b.chance - a.chance;
  for (const m of missions) {
    if (!m.blueprint_rewards.length) continue;
    const own = ownRequirement(m);
    const ladder = own && ladderOf(own);
    const standing = m.event_rewards.length ? "event" : you && standingOf(m, you.rows, you.completed, you.tags);
    const note =
      standing === "event"
        ? "Only while an event runs"
        : standing === "open"
          ? "You can take it"
          : standing && you
            ? reasonText(standing, m, ladder, you) || "Not open to you"
            : ladder
              ? windowText(ladder)
              : "Any rank";
    const name = nameOf(m.title)
      .replace(/<\/?EM\d>/g, "")
      .replace(/\\n|\n/g, " ")
      .trim();
    const title = name[0].toUpperCase() + name.slice(1);
    const faction = factionOf(m) ?? "No faction";
    for (const guid of new Set(m.blueprint_rewards.flatMap((p) => p.blueprints.map((b) => b.blueprint_record_guid)))) {
      const way: Way = { mission: m.mission_id, title, faction, standing, note, chance: blueprintChance(m, guid, owns) };
      const ways = by.get(guid) ?? new Map<string, Way>();
      const twin = ways.get(`${title}\u0000${faction}`);
      if (!twin || nearer(way, twin) < 0) ways.set(`${title}\u0000${faction}`, way);
      by.set(guid, ways);
    }
  }
  return new Map([...by].map(([guid, ways]) => [guid, [...ways.values()].sort((a, b) => nearer(a, b) || a.title.localeCompare(b.title))]));
}

// ── How close you are ─────────────────────────────────────────────────────

/** The list's groups, the closest to being crafted first. */
export const STAGES = [
  { id: "ready", label: "Ready to craft" },
  { id: "one", label: "One material short" },
  { id: "two", label: "Two materials short" },
  { id: "more", label: "More materials short" },
  { id: "yours", label: "Yours" },
  { id: "open", label: "Blueprint from a mission you can take" },
  { id: "mission", label: "Blueprint from a mission" },
  { id: "rank", label: "Blueprint behind a higher rank" },
  { id: "after", label: "Blueprint after another mission" },
  { id: "shut", label: "Blueprint in no mission you can reach" },
  { id: "none", label: "No mission gives the blueprint" },
  { id: "unknown", label: "Not yours" },
] as const;
export type Stage = (typeof STAGES)[number]["id"];
const STAGE_OF: Record<string, Stage> = { open: "open", higher: "rank", faction: "rank", after: "after" };

/** What is known of you, for `place`. */
export interface Mine {
  owns: (guid: string) => boolean;
  /** Null until the inventory was read. */
  stock: Stock | null;
  /** Null while the missions are not there. */
  ways: Map<string, Way[]> | null;
  markOf: (guid: string) => "planned" | "bookmarked" | null;
}

/** A row with what it is to you. */
export interface PlacedItem extends CraftItem {
  owned: number;
  /** A set's pieces you have a blueprint of, in any colour. */
  ownedPieces: string[];
  mark: "planned" | "bookmarked" | null;
  stage: Stage;
  /** The family that is closest to being crafted: what a pick opens. */
  lead: Family;
  /** The materials its recipe is short of, at the lowest quality it takes. */
  lacks: string[];
  /** How many crafts your stock is enough for; 0 until it is read. */
  times: number;
  /** Some of what it lacks is there, only too little or not good enough. */
  some: boolean;
  /** The nearest way to a blueprint you lack. */
  way: Way | null;
  /** The missions of the blueprints you lack. */
  ways: Way[];
}

const order = new Map(STAGES.map((s, i) => [s.id, i]));

export function place(item: CraftItem, mine: Mine): PlacedItem {
  const families = item.families.map((family) => {
    const lack = family.variants.filter((v) => !mine.owns(v.guid));
    const ways = lack.flatMap((v) => mine.ways?.get(v.guid) ?? []).sort((a, b) => NEAR.indexOf(a.standing) - NEAR.indexOf(b.standing) || b.chance - a.chance);
    const { materials } = family.variants[0];
    const lacks = mine.stock ? lacking(materials, mine.stock) : [];
    let stage: Stage;
    if (lack.length < family.variants.length) stage = !mine.stock || !materials.length ? "yours" : (["ready", "one", "two"] as const)[lacks.length] ?? "more";
    else if (!mine.ways) stage = "unknown";
    else if (!ways.length) stage = "none";
    else stage = ways[0].standing === null ? "mission" : (STAGE_OF[ways[0].standing] ?? "shut");
    return { family, stage, lacks, ways, owned: family.variants.length - lack.length };
  });
  const lead = families.reduce((a, b) => (order.get(b.stage)! - order.get(a.stage)! || b.lacks.length - a.lacks.length) < 0 ? b : a);
  const marks = item.families.flatMap((f) => f.variants.map((v) => mine.markOf(v.guid)));
  return {
    ...item,
    owned: families.reduce((n, f) => n + f.owned, 0),
    ownedPieces: families.filter((f) => f.owned).map((f) => f.family.shelf.piece),
    mark: marks.includes("planned") ? "planned" : marks.includes("bookmarked") ? "bookmarked" : null,
    stage: lead.stage,
    lead: lead.family,
    lacks: lead.lacks,
    times: mine.stock ? enoughFor(lead.family.variants[0].materials, mine.stock) : 0,
    some: lead.lacks.some((name) => mine.stock?.has(name)),
    way: lead.ways[0] ?? null,
    ways: families.flatMap((f) => f.ways),
  };
}

export const percent = (chance: number) => `${Math.round(chance * 1000) / 10}%`;

/** What stands between you and the item: a few words, and what they are about. */
export function sayOf(i: PlacedItem): { say: string; under: string } {
  const run = i.way?.chance ? { say: percent(i.way.chance), under: "a run" } : null;
  switch (i.stage) {
    case "ready":
      return { say: "Ready", under: `enough for ${i.times.toLocaleString("en-US")}` };
    case "one":
    case "two":
    case "more":
      return { say: i.lacks.length > 2 ? `${i.lacks.length} materials` : i.lacks.join(", "), under: i.some ? "too little in stock" : "none in stock" };
    case "yours":
      return !i.materials.size ? { say: "No recipe", under: "in the game's data" } : { say: [...i.materials].join(", "), under: "your stock is not read" };
    case "open":
      return run ?? { say: "Mission open", under: "" };
    case "mission":
      return run ?? { say: "From a mission", under: "" };
    case "none":
      return { say: "No mission", under: "gives the blueprint" };
    case "unknown":
      return { say: "", under: "" };
    default: {
      const note = i.way?.note ?? "";
      return note.startsWith("From ") ? { say: note.slice(5), under: "rank needed" } : { say: note, under: "for the blueprint" };
    }
  }
}

// ── The list ──────────────────────────────────────────────────────────────

export const SORTS = [
  { value: "near", label: "Closest to craft" },
  { value: "time", label: "Shortest to craft" },
  { value: "name", label: "Name" },
];

export function sortItems(items: PlacedItem[], sort: string): PlacedItem[] {
  const name = (a: PlacedItem, b: PlacedItem) => a.title.localeCompare(b.title);
  const seconds = (i: PlacedItem) => i.lead.variants[0].craftSeconds ?? Infinity;
  if (sort === "name") return items.toSorted(name);
  // Not a difference: two unknown times are Infinity - Infinity.
  if (sort === "time") return items.toSorted((a, b) => (seconds(a) === seconds(b) ? name(a, b) : seconds(a) < seconds(b) ? -1 : 1));
  return items.toSorted((a, b) => order.get(a.stage)! - order.get(b.stage)! || a.lacks.length - b.lacks.length || name(a, b));
}

/** The parts items fall into, in their order; none where it is all one. */
export function partsOf(items: CraftItem[]): string[] {
  const has = new Set(items.map((i) => i.part));
  return PARTS.filter((p) => has.has(p));
}

export interface ItemGroup {
  label: string;
  rows: PlacedItem[];
}

/** The rows under headings, each in the order it came in: by a kind's parts,
 *  else by how close one is, where that is the order. */
export function groupItems(items: PlacedItem[], by: "part" | "stage" | ""): ItemGroup[] {
  const groups =
    by === "part"
      ? partsOf(items).map((p) => ({ label: ["Light", "Medium", "Heavy"].includes(p) ? `${p} armour` : p, rows: items.filter((i) => i.part === p) }))
      : by === "stage"
        ? STAGES.map((s) => ({ label: s.label, rows: items.filter((i) => i.stage === s.id) }))
        : [{ label: "Items", rows: items }];
  return groups.filter((g) => g.rows.length);
}
