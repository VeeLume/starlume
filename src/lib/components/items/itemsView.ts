// My Items' Items page in what its shared parts draw: a row of the list, and
// the picked thing with all there is of it, wherever it is.

import { Archive, CircleDashed, Orbit, Puzzle, Rocket, User, Warehouse } from "lucide-svelte";
import type { CraftedView } from "$lib/bindings";
import { lookOf } from "$lib/catalog/look";
import { fmtN } from "$lib/catalog/model";
import { ARMOUR_SLOT, COMPONENTS, kitOf, shortPartName } from "./model/classify";
import { statDeltas } from "./model/crafted";
import { grouped, modelOf, qualityOf, standText, standsOf, unitsOf, type Row, type Stand } from "./model/owned";
import type { Places } from "./model/places";
import { isBricked, isFolder, isRented, type AreaKind, type ItemNode } from "./model/tree";
import { oreLook } from "./ore";
import type { LineView, LinkView, PaneView, Pill, RowView, SectionView, Tone } from "./view";

/** From here on a quality is a good one. */
export const GOOD_QUALITY = 500;
const good = (q: number): Tone => (q >= GOOD_QUALITY ? "good" : "");

/** An area's mark: storage, hangar, on you. */
export const areaLook = (kind: AreaKind | "none" | undefined): { icon: unknown; hue: string } =>
  kind === "hangar"
    ? { icon: Warehouse, hue: "var(--hue-teal)" }
    : kind === "carried"
      ? { icon: User, hue: "var(--hue-apricot)" }
      : kind === "adrift"
        ? { icon: Orbit, hue: "var(--hue-sand)" }
        : kind === "none" || !kind
          ? { icon: CircleDashed, hue: "var(--muted-foreground)" }
          : { icon: Archive, hue: "var(--hue-sky)" };

const GREY = "var(--muted-foreground)";
/** "Snipers" says what several are. */
const one = (part: string) => (["Gloves", "Trousers", "Shoes", "Cards and drives"].includes(part) ? part : part.replace(/s$/, ""));
const signed = (pct: number) => `${pct > 0 ? "+" : pct < 0 ? "−" : ""}${Math.abs(pct)}%`;
const grade = (n: number) => (n >= 1 && n <= 4 ? `Grade ${"ABCD"[n - 1]}` : "");
const SIZED = [...COMPONENTS, "Ship weapons", "Missiles and mounts", "Mining and salvage"];

/** What a craft changed, the most first. */
const changes = (c: CraftedView) =>
  statDeltas(c)
    .sort((a, b) => Math.abs(b.pct) - Math.abs(a.pct))
    .map((d) => ({ name: d.name, value: signed(d.pct), tone: (d.good > 0 ? "good" : d.good < 0 ? "bad" : "") as Tone, pct: d.pct }));

/** Its pieces in their order, those not owned too. */
function piecesOf(r: Row): { piece: string; nodes: ItemNode[] }[] {
  const have = grouped(r.nodes, (n) => ARMOUR_SLOT[n.item.kind.item_type] ?? "Other");
  return [...new Set([...r.set!.full, ...have.keys()])].map((piece) => ({ piece, nodes: have.get(piece) ?? [] }));
}

function pillsOf(r: Row, hue: string): Pill[] {
  const gone = r.nodes.filter(isBricked);
  const out: Pill[] = gone.length ? [{ name: "Bricked", value: gone.length > 1 ? fmtN(unitsOf(gone)) : undefined, tone: "bad", tip: "Left over from a ship that was replaced" }] : [];
  if (r.set)
    return [...out, ...piecesOf(r).map(({ piece, nodes }): Pill => ({ name: piece, value: unitsOf(nodes) > 1 ? fmtN(unitsOf(nodes)) : undefined, hue, hollow: !nodes.length, tip: nodes.length ? undefined : "You have none" }))];
  if (r.node.item.crafted)
    out.push(
      ...changes(r.node.item.crafted)
        .filter((d) => Math.abs(d.pct) >= 1)
        .map((d): Pill => ({ name: d.name, value: d.value, hue: GREY, tone: d.tone })),
    );
  if (r.what !== "plain")
    out.push(...kitOf(r.node).filter((k) => k.slot !== "Magazine").map((k): Pill => ({ name: shortPartName(k.part.name).replace(/ Flashlight$/, " light"), icon: Puzzle, hue: "var(--hue-sand)", tip: `${k.slot}: ${k.part.name}` })));
  else {
    if (r.versions.length > 1 || r.versions[0]?.name) out.push(...r.versions.map((v): Pill => ({ name: v.name || "Plain", value: v.n > 1 ? fmtN(v.n) : undefined, hue })));
    out.push(...r.ships.map(({ ship, n }): Pill => ({ name: `On ${shipName(ship.name)}`, value: n > 1 ? fmtN(n) : undefined, icon: Rocket, hue: GREY, tip: `${ship.name} has ${n === 1 ? "one" : fmtN(n)} fitted` })));
  }
  return out;
}
/** Without its maker, where that is said elsewhere or is no help. */
export const shipName = (name: string) => name.replace(/^(Aegis|Anvil|AOPOA|Argo|Banu|C\.O\.|CNOU|Consolidated Outland|Crusader|Drake|Esperia|Gatac|Greycat|Kruger|MISC|Mirai|Origin|RSI|Tumbril|Vanduul) /, "");

function factsOf(r: Row): string[] {
  const k = r.node.item.kind;
  const facts: string[] = [];
  if (r.kind === "Armour") facts.push(r.part === "Flight and other" ? (ARMOUR_SLOT[k.item_type] === "Undersuit" ? "Undersuit" : "Flight suit") : r.part);
  else if (r.kind === "Weapons" && r.versions.length > 1) facts.push(`${r.versions.length} versions`);
  else if (r.part && r.part !== "Other") facts.push(one(r.part));
  if (SIZED.includes(r.kind) && k.size) facts.push(`Size ${k.size}`);
  if (COMPONENTS.includes(r.kind)) facts.push(grade(k.grade));
  if (r.what !== "set" && r.what !== "plain" && r.n > 1) facts.push(`${r.n} held`);
  if (r.nodes.every(isRented)) facts.push("Rented");
  const out = facts.filter(Boolean);
  return out.length ? out : [r.kind];
}

export function itemRow(r: Row, places: Places): RowView {
  const look = lookOf(r.kind);
  const q = qualityOf(r.node);
  const pieces = r.set && r.set.full.length > 1 ? r.set : null;
  return {
    key: r.node.id,
    title: r.title,
    ...look,
    facts: factsOf(r),
    pills: pillsOf(r, look.hue),
    figure: q != null ? String(q) : pieces ? `${pieces.got} of ${pieces.full.length}` : fmtN(r.n),
    label: q != null ? "quality" : pieces ? "pieces" : "held",
    tone: q != null ? good(q) : pieces && r.full ? "good" : "",
    ...standText(standsOf(r.nodes, places)),
  };
}

/** What a pane can lead to. */
export interface ItemWays {
  /** A place, or an area of it, in the list. */
  at: (id: string) => void;
  /** A thing of yours by its tree id. */
  open: (id: string) => void;
  ship: (id: string) => void;
  /** Crafting is on. */
  crafting: boolean;
}

/** One place and what it lies in, as a line names it. */
export function standLine(s: Stand, value: string, ways: Pick<ItemWays, "at">): LineView {
  const look = areaLook(s.area?.kind);
  return { ...look, name: s.spot?.name ?? "In a ship", facts: [s.area?.name ?? "", s.box], value, press: s.area ? () => ways.at(s.area!.id) : undefined };
}
const rounds = (nodes: ItemNode[]) => (nodes.length === 1 && nodes[0].item.ammo != null ? `${fmtN(nodes[0].item.ammo)} rounds` : "");

/** `r` is the row of all there is of it, not only of what the list shows. */
export function itemPane(r: Row, places: Places, ways: ItemWays): PaneView {
  const look = lookOf(r.kind);
  const k = r.node.item.kind;
  const crafted = r.node.item.crafted;
  const stands = standsOf(r.nodes, places);
  const count = new Set(stands.map((s) => s.spot)).size;
  const sections: SectionView[] = [];

  if (crafted) {
    const made = changes(crafted);
    if (made.length) sections.push({ title: "What the craft changed", lines: made.map((d) => ({ name: d.name, value: d.value, tone: d.tone })) });
    if (crafted.ingredients.length)
      sections.push({
        title: "Made from",
        sum: "quality",
        lines: crafted.ingredients.map((g) => {
          const bulk = g.kind === "resource";
          const name = g.name ?? "Unknown material";
          return { ore: oreLook(name, bulk), name, facts: [bulk ? `${+(g.amount / 1e6).toFixed(3)} SCU` : `${fmtN(g.amount)} ${g.amount === 1 ? "piece" : "pieces"}`], value: fmtN(g.quality), tone: good(g.quality) };
        }),
      });
  }

  const kit = r.what === "plain" && r.nodes.length > 1 ? [] : kitOf(r.node);
  if (kit.length)
    sections.push({
      title: "Attached",
      lines: kit.map((a) => ({ icon: Puzzle, hue: "var(--hue-sand)", name: a.part.name, facts: [a.slot, a.state === "stock" ? "came with it" : ""], value: a.part.item.ammo != null ? `${fmtN(a.part.item.ammo)} rounds` : "" })),
    });

  let missing = 0;
  if (r.set) {
    const lines = piecesOf(r).flatMap(({ piece, nodes }): LineView[] => {
      if (!nodes.length) {
        missing++;
        return [{ ...look, name: piece, facts: ["You have none"], quiet: true }];
      }
      return [...grouped(nodes, (n) => n.name).values()].flatMap((l) => standsOf(l, places).map((s) => ({ ...standLine(s, fmtN(s.n), ways), ...look, name: l[0].name, facts: [s.spot?.name ?? "", s.area?.name ?? "", s.box] })));
    });
    sections.push({
      title: "Pieces",
      sum: "held",
      lines,
      link: missing ? { label: missing === 1 ? "Find the missing piece" : `Find the ${missing} missing pieces`, href: `/catalog?${new URLSearchParams({ q: r.title })}` } : undefined,
    });
  } else if (r.versions.some((v) => v.name)) {
    const of = grouped(r.nodes, (n) => modelOf(n.name).variant);
    sections.push({
      title: "Which ones, and where",
      sum: "held",
      lines: r.versions.flatMap((v) =>
        standsOf(of.get(v.name)!, places).map((s) => ({ ...standLine(s, fmtN(s.n), ways), ...look, name: v.name || "Plain", facts: [s.spot?.name ?? "", s.area?.name ?? "", s.box, rounds(s.nodes)] })),
      ),
    });
  } else
    sections.push({
      title: "Where",
      sum: "held",
      lines: stands.map((s) => {
        const line = standLine(s, fmtN(s.n), ways);
        return { ...line, facts: [...line.facts!, rounds(s.nodes)] };
      }),
    });

  // What a rack or a backpack holds, and what hangs on it that is no kit.
  const kids = r.nodes.flatMap((n) => n.kids.filter((x): x is ItemNode => x.type === "item" && x.item.kind.item_type !== "WeaponAttachment" && !isBricked(x)));
  const inside = grouped(kids, (x) => x.item.resource?.name ?? x.name);
  if (inside.size)
    sections.push({
      title: r.nodes.some(isFolder) ? "In it" : "Attached to it",
      sum: fmtN(unitsOf(kids)),
      lines: [...inside]
        .sort(([a], [b]) => a.localeCompare(b))
        .map(([name, l]) => ({ ...lookOf(""), name, value: fmtN(unitsOf(l)), press: isFolder(l[0].parent!) && !l[0].item.resource ? () => ways.open(l[0].id) : undefined })),
    });

  const fitted = r.ships.reduce((n, s) => n + s.n, 0);
  if (fitted)
    sections.push({
      title: "Fitted on your ships",
      sum: fmtN(fitted),
      lines: r.ships.map(({ ship, n }) => ({ icon: Rocket, hue: GREY, name: ship.name, value: fmtN(n), press: () => ways.ship(ship.id) })),
    });

  const q = qualityOf(r.node);
  const most = crafted ? changes(crafted)[0] : undefined;
  const where = { value: fmtN(count), label: count === 1 ? "place" : "places" };
  const held = { value: fmtN(r.n), label: "held" };
  const figures = crafted
    ? [...(q != null ? [{ value: fmtN(q), label: "average quality", good: q >= GOOD_QUALITY }] : []), ...(most ? [{ value: most.value, label: most.name.toLowerCase(), good: most.tone === "good", bad: most.tone === "bad" }] : []), held]
    : r.set
      ? [{ value: r.set.full.length > 1 ? `${r.set.got} of ${r.set.full.length}` : fmtN(r.n), label: "pieces", good: r.full }, { value: r.part === "Flight and other" ? "Other" : r.part, label: "class" }, held, where]
      : [
          held,
          where,
          ...(fitted ? [{ value: fmtN(fitted), label: "on ships" }] : []),
          ...(r.versions.length > 1 ? [{ value: fmtN(r.versions.length), label: "versions" }] : []),
          ...(SIZED.includes(r.kind) && k.size ? [{ value: String(k.size), label: "size" }] : []),
        ];

  const links: LinkView[] = [{ label: "Open in Items", href: `/catalog?${new URLSearchParams(r.set && r.nodes.length > 1 ? { q: r.title } : { sel: k.guid, q: r.node.name })}` }];
  if (crafted && ways.crafting) links.push({ label: "Open its recipe", href: `/crafting?${new URLSearchParams({ q: r.node.name })}` });
  const sub = [
    r.set ? "Armour set" : crafted ? "Crafted" : r.what === "kitted" ? "Kitted" : "",
    r.set ? "" : r.part && r.part !== "Other" && r.kind !== "Clothing" ? one(r.part) : r.kind,
    COMPONENTS.includes(r.kind) ? grade(k.grade) : "",
    r.nodes.every(isRented) ? "Rented" : "",
    r.nodes.every(isBricked) ? "Bricked" : "",
  ];
  return { key: r.node.id, title: r.title, ...look, sub: sub.filter(Boolean), figures: figures.slice(0, 4), sections, links };
}
