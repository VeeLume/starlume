// The rows of My Items (decision "My Items holds a place and a kind together"):
// one row for each weapon or part with its versions in it, one for each armour
// set with its pieces. What you made or kitted out has a row of its own. Pure.

import { ARMOUR_SLOT, COMPONENTS, armourSets, isFull, isKitted, kindOf, kitOf, partOf, type ArmourSet, type Kind } from "./classify";
import { avgIngredientQuality } from "./crafted";
import type { Area, Places, Spot } from "./places";
import { isBricked, isFolder, type ItemNode, type Node, type ShipNode, type Tree } from "./tree";

/** `Arclight "Glimmer" Pistol` → model `Arclight Pistol`, variant `Glimmer`;
 *  a name without a quoted part is its own model, variant "". */
export function modelOf(name: string): { model: string; variant: string } {
  const m = name.match(/["“]([^"”]+)["”]/);
  if (!m) return { model: name, variant: "" };
  const model = name
    .replace(m[0], " ")
    .replace(/[\s ]+/g, " ")
    .trim();
  return { model, variant: m[1].trim() };
}

/** The ship a thing is in or on. */
export function shipOf(n: Node): ShipNode | null {
  for (let x = n.parent; x; x = x.parent) if (x.type === "ship") return x;
  return null;
}
/** What it lies in, when that is not the place itself: a backpack, a rack, a
 *  ship. */
export function boxOf(n: Node): string {
  let b = n.parent;
  while (b && !isFolder(b)) b = b.parent;
  return b && b.type !== "place" ? b.name : "";
}
/** A part on a ship, not something lying in it. */
export const isFitted = (n: ItemNode) => n.item.fitted && !!shipOf(n);
/** On another thing (the scope of a rifle): it is shown with that. */
export const isAttached = (n: ItemNode) => n.parent?.type === "item" && !isFolder(n.parent);
/** The thing with a row of its own that `n` is, or is attached to. */
export function wholeOf(n: ItemNode): ItemNode {
  let x = n;
  while (isAttached(x)) x = x.parent as ItemNode;
  return x;
}

export type Show = "" | "ships" | "bricked";
/** What the list is made of: what is stored and on you, with `ships` the parts
 *  on your ships too, with `bricked` also what no longer works. */
export function ownedItems(tree: Tree, show: Show): ItemNode[] {
  return tree.items.filter((n) => !n.item.resource && !isAttached(n) && (show === "bricked" || !isBricked(n)) && (!!show || !isFitted(n)));
}

export type What = "crafted" | "kitted" | "set" | "plain";
export interface Row {
  key: string;
  what: What;
  kind: Kind;
  part: string;
  title: string;
  /** The first of them: what it is. */
  node: ItemNode;
  nodes: ItemNode[];
  /** How many, stacks counted. */
  n: number;
  set: ArmourSet | null;
  /** All pieces of the set are at one place, so you can put it on. */
  full: boolean;
  /** The versions held, "" the plain one, last. */
  versions: { name: string; n: number }[];
  /** More of them on your ships. */
  ships: { ship: ShipNode; n: number }[];
}

export const unitsOf = (nodes: ItemNode[]) => nodes.reduce((n, x) => n + x.item.stack, 0);
/** Lists of what `key` says is the same, in the order they come. */
export function grouped<T, K>(list: Iterable<T>, key: (x: T) => K): Map<K, T[]> {
  const out = new Map<K, T[]>();
  for (const x of list) {
    const k = key(x);
    const l = out.get(k);
    if (l) l.push(x);
    else out.set(k, [x]);
  }
  return out;
}

const whatOf = (n: ItemNode, kind: Kind): What => (n.item.crafted ? "crafted" : kind === "Weapons" && isKitted(n) ? "kitted" : kind === "Armour" ? "set" : "plain");
/** What makes two of them the same thing. */
function keyOf(n: ItemNode, kind: Kind, what: What): string {
  const i = n.item;
  switch (what) {
    case "crafted":
      return ["crafted", i.kind.guid, JSON.stringify(i.crafted), kitKey(n)].join("|");
    case "kitted":
      return ["kitted", i.kind.guid, kitKey(n)].join("|");
    case "set":
      return `set|${i.set?.key ?? armourSets([n])[0].key}`;
    case "plain":
      return `${kind}|${modelOf(n.name).model}`;
  }
}
const kitKey = (n: ItemNode) =>
  kitOf(n)
    .map((k) => k.part.item.kind.guid)
    .join(",");

/** The rows of a list. `fitted` are the parts on ships that are not in it. */
export function rowsOf(list: ItemNode[], places: Places, fitted: Map<string, ItemNode[]> = new Map()): Row[] {
  const rows = grouped(list, (n) => {
    const kind = kindOf(n.item.kind);
    return keyOf(n, kind, whatOf(n, kind));
  });
  return [...rows].map(([key, nodes]): Row => {
    const [node] = nodes;
    const kind = kindOf(node.item.kind);
    const what = whatOf(node, kind);
    const set = what === "set" ? armourSets(nodes)[0] : null;
    const weight = set?.weight === "Other" ? "Flight and other" : set?.weight;
    const named = what === "plain";
    const versions = named
      ? [...grouped(nodes, (n) => modelOf(n.name).variant)]
          .map(([name, l]) => ({ name, n: unitsOf(l) }))
          .sort((a, b) => Number(!a.name) - Number(!b.name) || a.name.localeCompare(b.name))
      : [];
    const guids = new Set(nodes.map((n) => n.item.kind.guid));
    const on = named ? [...guids].flatMap((g) => fitted.get(g) ?? []) : [];
    return {
      key,
      what,
      kind,
      part: weight ?? partOf(node.item.kind, kind),
      title: set ? set.name.replace(/ Armor\b/, "") : named ? modelOf(node.name).model : node.name,
      node,
      nodes,
      n: unitsOf(nodes),
      set,
      full: !!set && [...grouped(nodes, (n) => places.of(n)?.spot).entries()].some(([spot, l]) => spot && isFull(armourSets(l)[0])),
      versions,
      ships: [...grouped(on, (n) => shipOf(n)!)].map(([ship, l]) => ({ ship, n: unitsOf(l) })).sort((a, b) => a.ship.name.localeCompare(b.ship.name)),
    };
  });
}
/** The parts on your ships, by what they are. */
export const fittedBy = (tree: Tree) =>
  grouped(
    tree.items.filter((n) => isFitted(n) && !isAttached(n) && !isBricked(n)),
    (n) => n.item.kind.guid,
  );

/** What is worth finding among the many: what you made, kitted out, or can put
 *  on whole. */
export const isGear = (r: Row) => r.what === "crafted" || r.what === "kitted" || r.full;

// ── What the list shows ─────────────────────────────────────────────────────

export const ITEM_SORTS = [
  { value: "kind", label: "By kind" },
  { value: "name", label: "Name" },
  { value: "held", label: "Most held" },
];
export interface Group {
  label: string;
  rows: Row[];
  /** The kind it stands for, where the list is of all of them. */
  kind: Kind | "";
}

const RANK: Record<What, number> = { crafted: 0, kitted: 1, set: 2, plain: 2 };
const share = (r: Row) => (r.set && r.set.full.length > 1 ? r.set.got / r.set.full.length : 0);
const byName = (a: Row, b: Row) => a.title.localeCompare(b.title);
const byUse = (a: Row, b: Row) =>
  RANK[a.what] - RANK[b.what] || Number(b.full) - Number(a.full) || share(b) - share(a) || (COMPONENTS.includes(a.kind) || a.kind === "Ship weapons" ? a.node.item.kind.size - b.node.item.kind.size : 0) || byName(a, b);

/** The list under its headings. `view`: "gear", a kind, or "" for all. */
export function groupRows(rows: Row[], view: string, sort: string, parts: readonly string[], kinds: readonly Kind[]): Group[] {
  const group = (label: string, list: Row[], kind: Kind | "" = ""): Group => ({ label, rows: list, kind });
  let out: Group[];
  if (sort === "name") out = [group("", [...rows].sort(byName))];
  else if (sort === "held") out = [group("", [...rows].sort((a, b) => b.n - a.n || byName(a, b)))];
  else if (view === "gear")
    out = [
      group("Crafted", rows.filter((r) => r.what === "crafted").sort(byName)),
      group("Kitted weapons", rows.filter((r) => r.what === "kitted").sort(byName)),
      group("Full armour sets", rows.filter((r) => r.what === "set").sort(byName)),
    ];
  else if (!view) out = kinds.map((k) => group(k, rows.filter((r) => r.kind === k).sort(byUse), k));
  else {
    const made = (r: Row) => r.what === "crafted" || r.what === "kitted";
    const rest = rows.filter((r) => !made(r)).sort(byUse);
    out = [
      group("Crafted and kitted", rows.filter(made).sort(byUse)),
      ...(parts.length ? parts.map((p) => group(view === "Armour" && p !== "Flight and other" ? `${p} armour` : p, rest.filter((r) => r.part === p))) : [group(view, rest)]),
    ];
  }
  return out.filter((g) => g.rows.length);
}

// ── Where ───────────────────────────────────────────────────────────────────

export interface Stand {
  spot: Spot | null;
  area: Area | null;
  /** What it lies in there. */
  box: string;
  n: number;
  nodes: ItemNode[];
}
/** Where they are, a line for each place and what they lie in, most first. */
export function standsOf(nodes: ItemNode[], places: Places): Stand[] {
  return [...grouped(nodes, (n) => `${places.of(n)?.area.id ?? ""}|${boxOf(n)}`).values()]
    .map((l): Stand => {
      const at = places.of(l[0]);
      return { spot: at?.spot ?? null, area: at?.area ?? null, box: boxOf(l[0]), n: unitsOf(l), nodes: l };
    })
    .sort((a, b) => b.n - a.n || (a.spot?.name ?? "").localeCompare(b.spot?.name ?? ""));
}
/** The same in two words for a row: the place, and what of it. */
export function standText(stands: Stand[], amount: (s: Stand) => number = (s) => s.n): { place: string; under: string } {
  const bySpot = grouped(stands, (s) => s.spot);
  const boxes = new Set(stands.map((s) => s.box));
  if (bySpot.size > 1) {
    const sum = (l: Stand[]) => l.reduce((n, s) => n + amount(s), 0);
    const [most] = [...bySpot].sort((a, b) => sum(b[1]) - sum(a[1]))[0];
    return { place: `${bySpot.size} places`, under: most ? `most ${most.areas[0].kind === "carried" ? "on you" : `at ${most.name}`}` : "" };
  }
  const { spot, area, box } = stands[0];
  const place = spot?.name ?? "In a ship";
  if (boxes.size === 1 && box) return { place, under: box };
  if (new Set(stands.map((s) => s.area)).size > 1) return { place, under: "Storage and hangar" };
  return { place, under: area?.name || (boxes.size > 1 ? `${boxes.size} bags` : spot?.areas[0].kind === "carried" ? "Worn" : "") };
}

// ── The search ──────────────────────────────────────────────────────────────

/** What a search looks for in a thing: what it is, its version and set, what
 *  is on it, and where it is. */
export function searchText(n: ItemNode, places: Places): string {
  const kind = kindOf(n.item.kind);
  const at = places.of(n);
  const words = [
    ...[n.name, kind, partOf(n.item.kind, kind), ARMOUR_SLOT[n.item.kind.item_type], n.item.set?.name, n.item.crafted && "crafted"],
    ...kitOf(n).map((k) => k.part.name),
    ...[boxOf(n), shipOf(n)?.name, at?.spot.name, at?.spot.rest, at?.spot.planet, at?.spot.system, at?.area.name],
  ];
  return words.filter(Boolean).join(" ").toLowerCase();
}

/** A crafted thing's quality, as its materials make it. */
export const qualityOf = (n: ItemNode) => (n.item.crafted ? avgIngredientQuality(n.item.crafted) : null);
