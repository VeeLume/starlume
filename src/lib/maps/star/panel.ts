// What the panel beside the star map and the card on hover say about a place:
// what one can do there, then what is around it.

import type { OutpostKind, Service } from "$lib/bindings";
import {
  gap,
  gm,
  isBody,
  isMoon,
  isRestStop,
  km,
  nearTo,
  nearestMarker,
  outpostsOf,
  restName,
  shortName,
  systemOf,
  upOf,
  type Atlas,
  type Node,
  type System,
} from "./atlas";
import { OUTPOST, OUTPOSTS, kindName, rocksOf } from "./glyphs";
import { lasting, lightAt } from "./daylight";
import type { LayerId, Stop } from "./layers";
import { GROUP, SYSTEM, TRIP, focusOf, home, listOf, type At } from "./nav";
import { SERVICES, inShort } from "./services";
import { clamp, dot, len, middleOf, sub, unit } from "./vec";

export interface Figure {
  value: string;
  label: string;
}
export interface Row {
  node: Node;
  name: string;
  small: string;
  value: string;
  /** What sets it apart, as symbols. */
  has: Service[];
}
export interface Section {
  id: string;
  title: string;
  /** What its values count from, or how many it has. */
  note: string;
  rows: Row[];
  /** So many show until asked for all. */
  few: number;
}
/** What a layer shows, and where: its places by id, with what it says of each. */
export interface Find {
  id: string;
  layer: LayerId;
  name: string;
  /** Instead of the layer's own. */
  icon?: string;
  at: ReadonlyMap<string, string>;
}
export interface Found extends Omit<Find, "at"> {
  rows: Row[];
}
/** What of yours, or of a layer, is at a place. */
export interface Fact {
  layer: LayerId;
  name: string;
  small: string;
  value: string;
}
export interface Crumb {
  name: string;
  to: At;
}
export interface Panel {
  key: string;
  title: string;
  sub: string;
  figures: Figure[];
  crumbs: Crumb[];
  /** What the layers show around here. */
  found: Found[];
  sections: Section[];
  /** The body the panel is about. */
  body: Node | null;
  /** On its globe: how many of each kind of outpost it has. */
  kinds: { kind: OutpostKind; n: number }[];
  /** The planet has a surface to go down to. */
  surface: boolean;
}
export interface PanelWish {
  atlas: Atlas;
  at: At;
  here: Node | null;
  trip: { title: string; stops: Stop[]; jumps: number } | null;
  kind: OutpostKind | "";
  finds: Find[];
  services: (n: Node) => Service[];
}

/** What each kind of panel fills in itself. */
type Lists = Pick<Panel, "title" | "sub" | "figures" | "crumbs" | "sections">;

/** How many places a list starts with. */
export const FEW = 5;
const ALL = Infinity;

const count = (n: number, one: string, many = `${one}s`): Figure => ({ value: String(n), label: n === 1 ? one : many });
const byDistance = (from: (n: Node) => number) => (a: Node, b: Node) => from(a) - from(b) || a.name.localeCompare(b.name);
const off = (n: Node) => len(n.off ?? n.pos);
/** Where one lands first: cities, then stations, then the rest by name. */
const LANDING: Partial<Record<Node["kind"], number>> = { city: 0, station: 1, gateway: 1 };
const byLanding = (a: Node, b: Node) => (LANDING[a.kind] ?? 2) - (LANDING[b.kind] ?? 2) || Number(!!a.point) - Number(!!b.point) || shortName(a).localeCompare(shortName(b));

/** The cities and stations of a body. */
const townsOf = (s: System, body: Node) => (s.kids.get(body.id) ?? []).filter((n) => n.kind === "city" || n.kind === "station").sort(byLanding);
/** What is at a body: on it, around it, at its moons, and right beside it. */
function placesOf(s: System, body: Node): Node[] {
  const own = s.kids.get(body.id) ?? [];
  return [...own, ...own.filter(isMoon).flatMap((m) => s.kids.get(m.id) ?? []), ...s.free.filter((n) => nearTo(s, n) === body)];
}
const kindsOf = (outposts: Node[]) => OUTPOSTS.map((kind) => ({ kind, n: outposts.filter((x) => x.outpost === kind).length })).filter((k) => k.n);

/** Unknown while no session tells where you are: then it is left out. */
export function fromYou(atlas: Atlas, here: Node | null, n: Node): Figure[] {
  if (!here) return [];
  if (here.id === n.id) return [{ value: "Here", label: "where you are" }];
  const d = gap(atlas, here, n);
  return d === null ? [] : [{ value: gm(d), label: "from you" }];
}

export function panelOf(w: PanelWish): Panel {
  const { atlas, at } = w;
  const s = atlas.systems.get(at.system)!;
  const key = listOf(atlas, at, !!w.trip);
  const common = { key, body: null, kinds: [], surface: false, found: [] };
  const root: Crumb = { name: s.name, to: home(s.name) };
  if (key === GROUP && at.group) return { ...common, ...groupPanel(w, s, root) };
  if (key === TRIP && w.trip) {
    const { title, stops, jumps } = w.trip;
    const flown = stops.reduce((t, x) => t + (x.gm ?? 0), 0);
    return {
      ...common,
      title,
      sub: "Your trip",
      figures: [...(flown ? [{ value: gm(flown), label: "to fly" }] : []), count(stops.length, "stop"), ...(jumps ? [count(jumps, "jump")] : [])],
      crumbs: [{ name: s.name, to: { ...home(s.name), list: SYSTEM } }],
      sections: [],
    };
  }
  const body = atlas.nodes.get(key);
  if (key !== SYSTEM && body) return { ...common, ...bodyPanel(w, s, body, root), found: foundIn(w, placesOf(s, body), body) };
  return { ...common, ...systemPanel(w, s), found: foundIn(w, [...s.nodes.values()], null) };
}

function row(node: Node, value: string, small = "", has: Service[] = []): Row {
  return { node, name: shortName(node), value, small, has };
}

/** What each layer shows among these places. */
function foundIn(w: PanelWish, places: Node[], body: Node | null): Found[] {
  const near = (n: Node) => Number(n.up !== body?.id);
  return w.finds.map(({ at, ...f }) => ({
    ...f,
    rows: places
      .filter((n) => at.has(n.id))
      .sort((a, b) => (LANDING[a.kind] ?? 2) - (LANDING[b.kind] ?? 2) || near(a) - near(b) || byLanding(a, b))
      .map((n) => {
        const up = upOf(w.atlas, n) ?? nearTo(systemOf(w.atlas, n), n);
        return row(n, at.get(n.id)!, up && up !== body ? up.name : "");
      }),
  }));
}

function systemPanel(w: PanelWish, s: System): Lists {
  const fromStar = byDistance((n) => len(n.pos));
  const star = (l: Node[]) => [...l].sort(fromStar).map((n) => row(n, "", "", inShort(w.services(n))));
  const sections: Section[] = [
    { id: "planets", title: "Planets", note: "", rows: s.planets.map((p) => row(p, "", townsOf(s, p).map(shortName).join(", "))), few: ALL },
    { id: "gates", title: "Jump points", note: "", rows: star(s.places.filter((p) => p.kind === "gateway")), few: ALL },
    { id: "stops", title: "Rest stops", note: "", rows: star(s.free.filter(isRestStop)), few: FEW },
    { id: "towns", title: "Cities and stations", note: "", rows: star(s.free.filter((p) => p.kind === "city" || (p.kind === "station" && !p.point))), few: FEW },
    { id: "rocks", title: rocksOf(s.name), note: "", rows: star(s.free.filter((p) => p.kind === "rock")), few: 0 },
  ];
  return {
    title: s.name,
    sub: "System",
    figures: [],
    crumbs: w.trip ? [{ name: "Your trip", to: home(s.name) }] : [],
    sections: sections.filter((x) => x.rows.length),
  };
}

function bodyPanel(w: PanelWish, s: System, body: Node, root: Crumb): Lists & Pick<Panel, "body" | "kinds" | "surface"> {
  const { atlas, at } = w;
  const globe = !!focusOf(atlas, at)?.globe;
  const kids = [...(s.kids.get(body.id) ?? [])].sort(byDistance(off));
  const moons = kids.filter(isMoon);
  const outposts = outpostsOf(s, body).sort((a, b) => a.name.localeCompare(b.name));
  const sections: Section[] = [];
  const put = (id: string, title: string, note: string, rows: Row[], few = FEW) => {
    if (rows.length) sections.push({ id, title, note, rows, few });
  };
  const posts = (n: Node) => {
    const { value, label } = count(outpostsOf(s, n).length, "outpost");
    return value === "0" ? "" : `${value} ${label}`;
  };
  const place = (n: Node) => row(n, "", "", inShort(w.services(n)));
  put("towns", "Cities and stations", "", townsOf(s, body).map(place), ALL);
  if (!globe) put("moons", "Moons", "", moons.map((n) => row(n, posts(n), townsOf(s, n).map(shortName).join(", "))), ALL);
  if (globe) {
    for (const k of OUTPOSTS) {
      const of = outposts.filter((n) => n.outpost === k);
      if (!w.kind || w.kind === k) put(k, OUTPOST[k].many, String(of.length), of.map(place));
    }
    put("arrays", "Comm arrays", "", kids.filter((n) => n.kind === "array").map(place), 0);
  } else {
    const d = (n: Node) => len(sub(n.pos, body.pos));
    put("stops", "Rest stops", "", s.places.filter((n) => isRestStop(n) && n.around === body.id).sort(byDistance(d)).map(place), ALL);
    put("rocks", rocksOf(s.name), `from ${body.name}`, kids.filter((n) => n.kind === "rock").map((n) => row(n, gm(off(n)))), 0);
  }
  const planet = upOf(atlas, body);
  return {
    title: body.name,
    sub: planet ? `Moon of ${planet.name}` : `Planet in ${s.name}`,
    figures: body.day ? [{ value: lasting(body.day * 3600), label: "day length" }] : [],
    crumbs: [root, ...(planet ? [{ name: planet.name, to: { ...home(s.name), sel: planet.id } }] : [])],
    sections,
    body,
    kinds: globe ? kindsOf(outposts) : [],
    surface: !globe && outposts.length > 0,
  };
}

function groupPanel(w: PanelWish, s: System, root: Crumb): Lists {
  const { nodes, up, what } = w.at.group!;
  const body = up ? (s.nodes.get(up) ?? null) : null;
  const planet = body && upOf(w.atlas, body);
  const ground = nodes[0].kind === "outpost";
  const far = !ground && !!body;
  const rows = [...nodes]
    .sort(far ? byDistance(off) : (a, b) => a.name.localeCompare(b.name))
    .map((n) => row(n, far ? gm(off(n)) : "", ground ? kindName(n) : ""));
  const crumbs = [root, ...[planet, body].flatMap((b) => (b ? [{ name: b.name, to: { ...home(s.name), sel: b.id, globe: ground && b === body } }] : []))];
  if (what) {
    // The nearest first where the session tells where you are.
    const away = new Map(nodes.map((n) => [n, (w.here && gap(w.atlas, w.here, n)) ?? Infinity]));
    const at = (n: Node) => (body ? "" : (upOf(w.atlas, n)?.name ?? ""));
    const sorted = [...nodes].sort((a, b) => away.get(a)! - away.get(b)! || at(a).localeCompare(at(b)) || a.name.localeCompare(b.name));
    const known = Number.isFinite(away.get(sorted[0]));
    return {
      title: what,
      sub: body ? `${ground ? "On" : "Around"} ${body.name}` : `In ${s.name}`,
      figures: [count(nodes.length, "place"), ...(known ? [{ value: gm(away.get(sorted[0])!), label: "to the nearest" }] : [])],
      crumbs,
      sections: [{ id: GROUP, title: "Places", note: known ? "from you" : "", rows: sorted.map((n) => row(n, Number.isFinite(away.get(n)) ? gm(away.get(n)!) : "", at(n))), few: ALL }],
    };
  }
  return {
    title: `${nodes.length} ${ground ? "places" : rocksOf(s.name).toLowerCase()}`,
    sub: body ? `${ground ? "On" : "Around"} ${body.name}` : `In ${s.name}`,
    figures: ground ? [{ value: nearestMarker(middleOf(nodes.map((n) => n.off!))), label: "nearest marker" }] : [],
    crumbs,
    sections: [{ id: GROUP, title: ground ? "Places" : "Bases", note: far ? `from ${body.name}` : "", rows, few: ALL }],
  };
}

// ── An opened row ───────────────────────────────────────────────────────────

export interface Detail {
  /** The part of its name the row leaves out. */
  line: string;
  figures: Figure[];
  near: { node: Node; value: string }[];
  /** The gateway on the other side. */
  through: Node | null;
  /** Its body, where the list is not that body's. */
  open: Node | null;
}

/** How long the light stays as it is at a place on the ground. */
function lightOf(atlas: Atlas, n: Node, now: number): Figure[] {
  const up = upOf(atlas, n);
  if (!up || !n.off || n.group || (n.kind !== "outpost" && n.kind !== "city")) return [];
  const { day, turns } = lightAt(up, n.off, now);
  return turns === null ? [{ value: day ? "Day" : "Night", label: "always" }] : [{ value: lasting(turns), label: day ? "until sunset" : "until sunrise" }];
}

export function detailOf(atlas: Atlas, n: Node, key: string, here: Node | null, now: number): Detail {
  const s = systemOf(atlas, n);
  const up = upOf(atlas, n);
  const figures: Figure[] = [];
  if (n.kind === "outpost" && n.off) figures.push({ value: nearestMarker(n.off), label: "nearest marker" });
  else if (!up) figures.push({ value: gm(len(n.pos)), label: "from the star" });
  else if (n.kind !== "city" && key !== up.id) figures.push({ value: gm(off(n)), label: `from ${up.name}` });
  figures.push(...fromYou(atlas, here, n), ...lightOf(atlas, n, now));
  let near: Detail["near"] = [];
  if (n.kind === "outpost" && up && n.off) {
    const a = unit(n.off);
    near = (s.kids.get(up.id) ?? [])
      .filter((x) => x !== n && x.off && (x.kind === "outpost" || x.kind === "city"))
      .map((x) => ({ node: x, d: Math.acos(clamp(dot(a, unit(x.off!)), -1, 1)) * up.radius }))
      .sort((x, y) => x.d - y.d)
      .slice(0, 3)
      .map(({ node, d }) => ({ node, value: km(d) }));
  }
  return {
    line: restName(n),
    figures,
    near,
    through: atlas.gates.find(([a]) => a.id === n.id)?.[1] ?? null,
    open: up && key !== up.id ? up : null,
  };
}

/** "Station near Crusader": what a place is and where. */
export function roleOf(atlas: Atlas, n: Node): string {
  const kind = n.kind === "marker" ? "Orbital marker" : kindName(n);
  const up = upOf(atlas, n);
  if (up) return isMoon(n) ? `Moon of ${up.name}` : `${kind} ${n.kind === "city" || n.kind === "outpost" ? "on" : "at"} ${up.name}`;
  const beside = nearTo(systemOf(atlas, n), n);
  return beside ? `${kind} near ${beside.name}` : kind;
}

// ── On hover ────────────────────────────────────────────────────────────────

export interface Tip {
  title: string;
  sub: string;
  figures: Figure[];
  /** What one can do there; at a planet or moon, in its cities and stations. */
  offers: { title: string; of: Service[] }[];
  /** Of a body without any: what is on the ground. */
  kinds: { kind: OutpostKind; n: number }[];
  facts: Fact[];
  /** Facts left out. */
  more: number;
}
const FACTS = 4;
/** More places than this are a number. */
const NAMED = 3;

/** What several places offer alike is said once, then what only one has. */
export function offersOf(places: { name: string; has: Service[] }[]): Tip["offers"] {
  const all = places.filter((p) => p.has.length);
  const out = new Map<string, Tip["offers"][number]>();
  for (const s of SERVICES) {
    const names = all.filter((p) => p.has.includes(s)).map((p) => p.name);
    if (!names.length) continue;
    const list = names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0];
    const title = names.length === 1 && all.length > 1 ? `Only ${list}` : list;
    const offer = out.get(title) ?? { title, of: [] };
    offer.of.push(s);
    out.set(title, offer);
  }
  const rank = (title: string) => (title.startsWith("Only ") ? all.findIndex((p) => title === `Only ${p.name}`) + 1 : 0);
  return [...out.values()].sort((a, b) => rank(a.title) - rank(b.title));
}

/** What a place is, in short. `of` are the places its marks stand for: with a
 *  planet's it says where around it they are, or how many. */
export function tipOf(atlas: Atlas, n: Node, title: string, of: Node[], facts: (n: Node) => Fact[], services: (n: Node) => Service[], now: number): Tip {
  const s = systemOf(atlas, n);
  const up = upOf(atlas, n);
  const beside = nearTo(s, n);
  const figures: Figure[] = [];
  if (!n.group && n.kind !== "marker" && !isBody(n)) {
    if (beside) figures.push({ value: gm(len(apart(n, beside))), label: `from ${beside.name}` });
    else if (!up) figures.push({ value: gm(len(n.pos)), label: "from the star" });
    else if (n.kind !== "city" && n.kind !== "outpost") figures.push({ value: gm(off(n)), label: `from ${up.name}` });
    figures.push(...lightOf(atlas, n, now));
  }
  const all = [...(n.group || n.kind === "marker" ? [] : facts(n)).map((f) => ({ ...f, small: "" })), ...of.filter((x) => x.id !== n.id).sort(byLanding).flatMap((x) => facts(x).map((f) => ({ ...f, small: shortName(x) })))];
  // The same at several places is one fact, where it has no value to tell.
  const lines: (Fact & { at: string[] })[] = [];
  for (const f of all) {
    const same = f.value || !f.small ? undefined : lines.find((l) => l.layer === f.layer && l.name === f.name && l.at.length);
    if (same) same.at.push(f.small);
    else lines.push({ ...f, at: f.small && !f.value ? [f.small] : [] });
  }
  const told = lines.map(({ at, ...f }): Fact => (at.length > NAMED ? { ...f, small: "", value: `${at.length} places` } : at.length ? { ...f, small: at.join(", ") } : f));
  const towns = isBody(n) ? townsOf(s, n).map((t) => ({ name: shortName(t), has: inShort(services(t)) })) : [{ name: "", has: n.group ? [] : inShort(services(n)) }];
  const offers = offersOf(towns);
  const most = lines.length > FACTS + 1 ? FACTS : FACTS + 1;
  return { title, sub: roleOf(atlas, n), figures, offers, kinds: isBody(n) && !offers.length ? kindsOf(outpostsOf(s, n)) : [], facts: told.slice(0, most), more: Math.max(0, lines.length - most) };
}
const apart = (a: Node, b: Node) => sub(a.pos, b.pos);

// ── Search ──────────────────────────────────────────────────────────────────

/** Places of every system whose name has the text, best first. */
export function search(atlas: Atlas, text: string, most = 8): Node[] {
  const q = text.trim().toLowerCase();
  if (q.length < 2) return [];
  return [...atlas.nodes.values()]
    .map((n) => {
      const name = shortName(n);
      const rest = restName(n);
      return { n, at: (rest ? `${name} ${rest}` : name).toLowerCase().indexOf(q) };
    })
    .filter((x) => x.at >= 0)
    .sort((a, b) => a.at - b.at || Number(isBody(b.n)) - Number(isBody(a.n)) || a.n.name.length - b.n.name.length || a.n.name.localeCompare(b.n.name))
    .slice(0, most)
    .map((x) => x.n);
}
/** "Outpost, Daymar, Stanton": what and where a hit is. */
export const whereabouts = (atlas: Atlas, n: Node): string => [kindName(n), upOf(atlas, n)?.name, n.system].filter(Boolean).join(", ");
