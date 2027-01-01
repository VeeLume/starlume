// The Items page: its kinds and their parts, an armour's pieces and colours as
// one row, the places items are sold and found at, and the easiest way to get
// each. Pure; what is yours comes in as functions.

import type { CatalogBoxNameView, CatalogFactView, CatalogItemView, CatalogPlaceView, CatalogSource } from "$lib/bindings";
import { SOURCES, boxName, fmtChance, fmtCraft, fmtN, found, plural, type Shelved } from "./model";

// ── Kinds and parts ─────────────────────────────────────────────────────────

export const KIND_GROUPS = [
  {
    name: "For ships",
    kinds: ["Shields", "Power plants", "Coolers", "Quantum drives", "Jump drives", "Radars", "Ship weapons", "Missiles and mounts", "Mining and salvage"],
  },
  { name: "For you", kinds: ["Armour", "Weapons", "Attachments", "Clothing", "Food and drink", "Medical and tools"] },
];
export const KINDS = KIND_GROUPS.flatMap((g) => g.kinds);

/** A shelf that is a part of a kind, not one of its own: its kind, and what
 *  the part is called there. */
const PART_OF: Record<string, [kind: string, part?: string]> = {
  "Missiles and torpedoes": ["Missiles and mounts", "Missiles"],
  "Missile racks": ["Missiles and mounts", "Racks"],
  "Gimbals and turrets": ["Missiles and mounts", "Mounts"],
  Bombs: ["Missiles and mounts"],
  "Mining lasers": ["Mining and salvage"],
  "Mining modules": ["Mining and salvage"],
  "Tractor beams": ["Mining and salvage"],
  "Salvage modules": ["Mining and salvage"],
  Hats: ["Clothing"],
  "Glasses and goggles": ["Clothing", "Glasses"],
  Shirts: ["Clothing"],
  Jackets: ["Clothing"],
  Gloves: ["Clothing"],
  Trousers: ["Clothing"],
  Shoes: ["Clothing"],
  Food: ["Food and drink"],
  Drinks: ["Food and drink"],
  "Medical and tools": ["Medical and tools"],
  "Mining gadgets": ["Medical and tools"],
  Other: ["Medical and tools"],
};

const WEAPONS: Record<string, string> = {
  Pistol: "Pistols",
  "Toy Pistol": "Pistols",
  "Frag Pistol": "Pistols",
  SMG: "SMGs",
  "Assault Rifle": "Rifles",
  Rifle: "Rifles",
  Shotgun: "Shotguns",
  "Sniper Rifle": "Snipers",
  Crossbow: "Snipers",
  LMG: "LMGs",
  HMG: "LMGs",
  Knife: "Melee",
  Launcher: "Launchers",
  "Missile Launcher": "Launchers",
  "Grenade Launcher": "Launchers",
  Grenade: "Launchers",
  Railgun: "Launchers",
  Utility: "Tools",
  "Medical Device": "Tools",
  "Tractor Beam": "Tools",
  "Fire Extinguisher": "Tools",
};
const ATTACHMENTS: Record<string, string> = { Magazine: "Magazines", Optic: "Optics", Barrel: "Barrels", Underbarrel: "Underbarrel" };
const WEIGHTS = ["Light", "Medium", "Heavy"];
const LOOSE = "Flight and other";

/** Every part, in the order they stand. A size is a part by itself. */
const PARTS = [
  ...["Missiles", "Racks", "Mounts", "Bombs", "Mining lasers", "Mining modules", "Tractor beams", "Salvage modules"],
  ...[...WEIGHTS, LOOSE],
  ...["Pistols", "SMGs", "Rifles", "Shotguns", "Snipers", "LMGs", "Launchers", "Melee", "Tools"],
  ...["Magazines", "Optics", "Barrels", "Underbarrel"],
  ...["Hats", "Glasses", "Shirts", "Jackets", "Gloves", "Trousers", "Shoes", "Food", "Drinks", "Medical and tools", "Mining gadgets", "Other"],
];
const sizeOf = (stat: string | null) => /^S(\d+)$/.exec(stat ?? "")?.[1];
const partOrder = (part: string) => {
  const size = /^Size (\d+)$/.exec(part);
  return size ? Number(size[1]) - 100 : PARTS.indexOf(part);
};

function placeInKind(x: Shelved): { kind: string; part: string } {
  const { name, scope } = x.shelf;
  const stat = x.item.stat;
  if (scope === "Armour") return { kind: "Armour", part: WEIGHTS.includes(stat ?? "") ? stat! : LOOSE };
  if (name === "Personal weapons") return { kind: "Weapons", part: WEAPONS[stat ?? ""] ?? "Other" };
  if (name === "Attachments and magazines") return { kind: "Attachments", part: ATTACHMENTS[stat ?? ""] ?? "Other" };
  const own = PART_OF[name];
  if (own) return { kind: own[0], part: own[1] ?? name };
  const size = sizeOf(stat);
  return { kind: name, part: size ? `Size ${size}` : "Other" };
}

// ── Entries ─────────────────────────────────────────────────────────────────

/** One item of an entry: a piece in a colour, a colourway or a version. */
export interface Member extends Shelved {
  /** "Helmet"; empty for what is no armour. */
  piece: string;
  /** What sets it apart from its like; empty for the plain one. */
  label: string;
}

/** One row of the page: an armour with all its pieces and colours, or an item
 *  with its versions. */
export interface Entry {
  key: string;
  title: string;
  kind: string;
  part: string;
  /** An armour: its pieces are its members. */
  set: boolean;
  members: Member[];
}

/** An entry with those of its members the filters leave. */
export interface Hit {
  entry: Entry;
  members: Member[];
}

const PIECES: Record<string, string> = { Helmets: "Helmet", Cores: "Core", Arms: "Arms", Legs: "Legs", Backpacks: "Backpack", Undersuits: "Undersuit" };
const PIECE_ORDER = Object.values(PIECES);
const PIECE_WORD = /\s(?:Helmet|Core|Arms|Legs|Backpack|Undersuit|Armor|Armour)\b/;

/** An armour piece's name as its set's and its colour: "Arden-SL Core Red". */
export function splitArmour(name: string): { set: string; colour: string } {
  const at = PIECE_WORD.exec(name);
  if (!at) return { set: name, colour: "" };
  const colour = name.slice(at.index + at[0].length).trim();
  return { set: name.slice(0, at.index).trim(), colour: colour.replace(/^\((.*)\)$/, "$1") };
}

const byLabel = (a: string, b: string) => Number(!!a) - Number(!!b) || a.localeCompare(b);

export function entriesOf(items: Shelved[]): Entry[] {
  const groups = new Map<string, Member[]>();
  for (const x of items) {
    const armour = x.shelf.scope === "Armour" ? splitArmour(x.item.name) : null;
    const key = armour ? `set:${armour.set}` : x.item.family;
    const member: Member = { ...x, piece: PIECES[x.shelf.name] ?? "", label: armour ? armour.colour : (x.item.label ?? "") };
    const l = groups.get(key);
    if (l) l.push(member);
    else groups.set(key, [member]);
  }
  return [...groups].map(([key, members]) => {
    members.sort((a, b) => PIECE_ORDER.indexOf(a.piece) - PIECE_ORDER.indexOf(b.piece) || byLabel(a.label, b.label));
    const set = key.startsWith("set:");
    const { kind } = placeInKind(members[0]);
    return {
      key,
      title: set ? key.slice(4) : members.length > 1 ? members[0].item.familyName : members[0].item.name,
      kind,
      part: commonPart(members),
      set,
      members,
    };
  });
}

/** What most members are; an armour is as heavy as its body, whatever the
 *  backpack says. */
function commonPart(members: Member[]): string {
  const body = members.filter((m) => ["Core", "Arms", "Legs"].includes(m.piece));
  const count = new Map<string, number>();
  for (const m of body.length ? body : members) {
    const { part } = placeInKind(m);
    count.set(part, (count.get(part) ?? 0) + 1);
  }
  return [...count].sort((a, b) => b[1] - a[1])[0][0];
}

/** The hits whose members pass, with those that do. */
export const narrow = (hits: Hit[], ok: (m: Member) => boolean): Hit[] =>
  hits.flatMap(({ entry, members }) => {
    const left = members.filter(ok);
    return left.length ? [{ entry, members: left }] : [];
  });

export const matching = (entries: Entry[], words: string[]): Hit[] =>
  entries.flatMap((entry) => {
    const members = words.length ? entry.members.filter((m) => found(m, words)) : entry.members;
    return members.length ? [{ entry, members }] : [];
  });

/** The parts of a kind that `entries` have, in order. */
export const partsOf = (entries: Entry[]): string[] => [...new Set(entries.map((e) => e.part))].sort((a, b) => partOrder(a) - partOrder(b));

export const labelsOf = (members: Member[]): string[] => [...new Set(members.map((m) => m.label))].sort(byLabel);

/** What the ones without a label of their own are called. */
export const plainLabel = (entry: Entry) => (entry.set ? "Base" : "Standard");

/** Armour and clothes differ in colour, the rest in more than that. */
export const variantWord = (entry: Entry) => (entry.set || entry.kind === "Clothing" ? "colour" : "version");

// ── Places ──────────────────────────────────────────────────────────────────

export interface Place extends CatalogPlaceView {
  key: string;
  index: number;
}

export const placeKey = (source: CatalogSource, system: string, name: string) => `${source}:${system}:${name}`;
export const placesOf = (views: CatalogPlaceView[]): Place[] => views.map((p, index) => ({ ...p, index, key: placeKey(p.source, p.system, p.name) }));

/** A place as players call it. */
export function placeName(name: string): string {
  if (name === "Green Imperial Housing Exchange") return "GrimHEX";
  return /^[A-Z]{3}-L\d(?= )/.exec(name)?.[0] ?? name;
}

/** Where a place is, or how many there are of its kind. */
export function placeText(p: CatalogPlaceView): string[] {
  if (p.source === "shop") return [p.body || (/Gateway/.test(p.name) ? "Jump point" : p.system)];
  return [p.places > 1 ? plural(p.places, "place") : "", p.body].filter(Boolean);
}

export const isAt = (x: Shelved, place: Place) => (place.source === "shop" ? x.item.shops : x.item.loot).some(([p]) => p === place.index);

/** How many of `hits` each place has. */
export function countPlaces(hits: Hit[]): Map<number, number> {
  const out = new Map<number, number>();
  for (const { members } of hits) {
    const here = new Set<number>();
    for (const { item } of members) {
      for (const [p] of item.shops) here.add(p);
      for (const [p] of item.loot) here.add(p);
    }
    for (const p of here) out.set(p, (out.get(p) ?? 0) + 1);
  }
  return out;
}

const SYSTEMS = ["Stanton", "Pyro", "Nyx"];

/** The places of one kind that have something, by system, the most first. */
export function placeGroups(places: Place[], source: CatalogSource, counts: Map<number, number>): { system: string; places: { place: Place; n: number }[] }[] {
  const by = new Map<string, { place: Place; n: number }[]>();
  for (const place of places) {
    const n = counts.get(place.index);
    if (place.source !== source || !n) continue;
    const l = by.get(place.system);
    if (l) l.push({ place, n });
    else by.set(place.system, [{ place, n }]);
  }
  const at = (s: string) => (SYSTEMS.includes(s) ? SYSTEMS.indexOf(s) : SYSTEMS.length);
  return [...by]
    .sort(([a], [b]) => at(a) - at(b) || a.localeCompare(b))
    .map(([system, l]) => ({ system, places: l.sort((a, b) => b.n - a.n || a.place.name.localeCompare(b.place.name)) }));
}

// ── The way to get it ───────────────────────────────────────────────────────

/** What the words about an item need beside it. */
export interface Around {
  places: Place[];
  boxes: CatalogBoxNameView[];
  owns: (blueprint: string) => boolean;
  /** Your blueprints were read: one that is not yours is known not to be. */
  read: boolean;
}

/** One way to get an item, as a figure with its unit and what stands under it. */
export interface Way {
  source: CatalogSource;
  /** Several of them, and this is the lowest. */
  from: boolean;
  /** A price, a chance, or a few words. */
  figure: string;
  /** Empty for words. */
  unit: string;
  under: string;
}

const EASE: Record<CatalogSource, number> = { shop: 0, craft: 1, market: 2, loot: 3, ship: 4, reward: 5 };
/** A blueprint you have yet to get makes crafting the longest way. */
const ease = (item: CatalogItemView, s: CatalogSource, owns: Around["owns"]) => (s === "craft" && !(item.craft && owns(item.craft.blueprint)) ? 6 : EASE[s]);

/** An item's ways, the easiest first. */
export const waysOf = (item: CatalogItemView, owns: Around["owns"]): CatalogSource[] =>
  [...item.sources].sort((a, b) => ease(item, a, owns) - ease(item, b, owns) || SOURCES.indexOf(a) - SOURCES.indexOf(b));

const costOf = (item: CatalogItemView) => item.shops[0]?.[1] ?? item.market?.price ?? Infinity;

/** The members, the one easiest to get first. */
export function byEase(members: Member[], owns: Around["owns"]): Member[] {
  const rank = new Map(
    members.map((m) => {
      const way = waysOf(m.item, owns)[0];
      return [m, way ? ease(m.item, way, owns) : 7];
    }),
  );
  return [...members].sort((a, b) => rank.get(a)! - rank.get(b)! || costOf(a.item) - costOf(b.item) || (b.item.loot[0]?.[1] ?? 0) - (a.item.loot[0]?.[1] ?? 0));
}

const shortPlace = (name: string) => placeName(name).replace(/ \(.*\)$/, "").replace(/ Service Station$/, "");

/** The easiest way to any of the members; null when none is known. */
export function easiest(members: Member[], { places, owns, read }: Around): Way | null {
  const { item } = byEase(members, owns)[0];
  const source = waysOf(item, owns)[0];
  const words = { source, from: false, unit: "" };
  switch (source) {
    case "shop": {
      const [place, price] = item.shops[0];
      const several = members.some((m) => m.item.shops.length && m.item.shops[0][1] !== price);
      const more = item.shops.length - 1;
      return { source, from: several, figure: fmtN(price), unit: "aUEC", under: shortPlace(places[place].name) + (more ? ` and ${more} more` : "") };
    }
    case "craft": {
      const { blueprint, seconds } = item.craft!;
      return {
        ...words,
        figure: owns(blueprint) ? "You can craft it" : read ? "Needs its blueprint" : "Can be crafted",
        under: seconds ? `${fmtCraft(seconds)} to craft` : "",
      };
    }
    case "market": {
      const { price, listings } = item.market!;
      return { source, from: false, figure: `~${fmtN(price)}`, unit: "aUEC", under: listings ? `${plural(listings, "player offers", "players offer")} it` : "No offer right now" };
    }
    case "loot": {
      const [place, chance] = item.loot[0];
      return { source, from: false, figure: fmtChance(chance), unit: "a box", under: places[place].name };
    }
    case "ship":
      return { ...words, figure: plural(item.ships, "mission ship"), under: "" };
    case "reward":
      return { ...words, figure: "Mission reward", under: "" };
    default:
      return null;
  }
}

/** The members at a place, the best offer there first. */
export function bestAt(members: Member[], place: Place): Member[] {
  const here = (m: Member) => (place.source === "shop" ? m.item.shops : m.item.loot).find(([p]) => p === place.index)?.[1];
  return members
    .filter((m) => here(m) != null)
    .sort((a, b) => (place.source === "shop" ? here(a)! - here(b)! : here(b)! - here(a)!));
}

/** What a place has to offer of the members. */
export function atPlace(members: Member[], place: Place, { places, boxes }: Around): Way | null {
  const [best, ...others] = bestAt(members, place);
  if (!best) return null;
  if (place.source === "loot") {
    const [, chance, box] = best.item.loot.find(([p]) => p === place.index)!;
    return { source: "loot", from: false, figure: fmtChance(chance), unit: "a box", under: boxName(box == null ? { name: null, body: false } : boxes[box]) };
  }
  const priceOf = (m: Member) => m.item.shops.find(([p]) => p === place.index)![1];
  const price = priceOf(best);
  const [least, low] = best.item.shops[0];
  return {
    source: "shop",
    from: others.some((m) => priceOf(m) !== price),
    figure: fmtN(price),
    unit: "aUEC",
    under: low < price ? `${fmtN(low)} in ${shortPlace(places[least].name)}` : best.item.shops.length > 1 ? "Nowhere cheaper" : "Only here",
  };
}

// ── The list ────────────────────────────────────────────────────────────────

export const SORTS = [
  { value: "kind", label: "By kind" },
  { value: "price", label: "Lowest price" },
  { value: "name", label: "Name" },
];

/** What the heading above a row says of it already. */
export type Heading = "" | "kind" | "part";

export interface Group {
  label: string;
  hits: Hit[];
}

/** The hits in order under their headings; one without a label has none. */
export function groupHits(hits: Hit[], sort: string, heading: Heading, place: Place | null): Group[] {
  const name = (a: Hit, b: Hit) => a.entry.title.localeCompare(b.entry.title);
  if (sort === "price") {
    const at = place?.source === "shop" ? place.index : null;
    const cost = new Map(hits.map((h) => [h, Math.min(...h.members.map((m) => (at == null ? costOf(m.item) : (m.item.shops.find(([p]) => p === at)?.[1] ?? Infinity))))]));
    // Two without a price: Infinity less Infinity is no number.
    const gap = (a: Hit, b: Hit) => (cost.get(a) === cost.get(b) ? 0 : cost.get(a)! - cost.get(b)!);
    return [{ label: "", hits: [...hits].sort((a, b) => gap(a, b) || name(a, b)) }];
  }
  if (sort === "name") return [{ label: "", hits: [...hits].sort(name) }];
  const sorted = [...hits].sort(
    (a, b) => KINDS.indexOf(a.entry.kind) - KINDS.indexOf(b.entry.kind) || partOrder(a.entry.part) - partOrder(b.entry.part) || name(a, b),
  );
  if (!heading) return [{ label: "", hits: sorted }];
  const groups: Group[] = [];
  for (const h of sorted) {
    const label = h.entry[heading];
    const last = groups.at(-1);
    if (last?.label === label) last.hits.push(h);
    else groups.push({ label, hits: [h] });
  }
  return groups.map((g) => ({ ...g, label: WEIGHTS.includes(g.label) ? `${g.label} armour` : g.label }));
}

/** A row of the list: an entry, or one of its colours or versions under it. */
export interface Row {
  key: string;
  entry: Entry;
  members: Member[];
  title: string;
  sub: boolean;
  /** How many colours or versions it opens; 0 for one that opens none. */
  more: number;
  open: boolean;
}

export function rowsOf(hits: Hit[], isOpen: (key: string) => boolean): Row[] {
  return hits.flatMap(({ entry, members }) => {
    const labels = labelsOf(members);
    const more = labels.length > 1 ? labels.length : 0;
    const open = more > 0 && isOpen(entry.key);
    // One colour left of several: the row is that one.
    const only = !more && members.length === 1 && entry.members.length > 1 && !entry.set;
    const row: Row = { key: entry.key, entry, members, title: only ? members[0].item.name : entry.title, sub: false, more, open };
    if (!open) return [row];
    return [
      row,
      ...labels.map((label): Row => ({
        key: `${entry.key}|${label}`,
        entry,
        members: members.filter((m) => m.label === label),
        title: label || plainLabel(entry),
        sub: true,
        more: 0,
        open: false,
      })),
    ];
  });
}

export const piecesOf = (members: Member[]): string[] => [...new Set(members.map((m) => m.piece))].filter(Boolean);

/** The facts under a row's name, without what its heading says. */
export function factsOf({ entry, members, sub }: Pick<Row, "entry" | "members" | "sub">, heading: Heading): string[] {
  if (entry.set) return piecesOf(members);
  if (sub) return [];
  const { item, shelf } = members[0];
  const size = sizeOf(item.stat);
  const storage = item.note === "storage";
  const one = heading === "" || (heading === "kind" && shelf.name !== entry.kind) ? shelf.one : "";
  return [
    // "Assault Rifle" says more than "Personal weapon".
    item.stat && !size && !storage ? item.stat : one,
    size && !(heading === "part" && entry.part === `Size ${size}`) ? `Size ${size}` : "",
    storage ? `${item.stat} storage` : "",
    item.grade >= 1 && item.grade <= 4 ? `Grade ${"ABCD"[item.grade - 1]}` : "",
    storage ? "" : (item.note ?? ""),
    item.maker === "Unknown" ? "" : (item.maker ?? ""),
  ].filter(Boolean);
}

/** An item's facts as the few figures its pane starts with, as many short ones
 *  as stand side by side, and the rest. Who makes it stands under its name. */
export function figuresOf(facts: CatalogFactView[]): { figures: CatalogFactView[]; rest: CatalogFactView[] } {
  const told = facts.filter((f) => f.label !== "Maker");
  const figures: CatalogFactView[] = [];
  /** In letters of the caption; those of a figure are larger. */
  let room = 48;
  for (const f of told) {
    const wide = Math.max(f.value.length * 1.6, f.label.length);
    if (figures.length === 4 || f.value.length > 15 || wide > room) continue;
    figures.push(f);
    room -= wide;
  }
  return { figures, rest: told.filter((f) => !figures.includes(f)) };
}
