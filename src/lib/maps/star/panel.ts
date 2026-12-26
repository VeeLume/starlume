// What the panel beside the star map says about where one is: the figures on
// top and the lists below, nearest first (the map answers "where", so every
// list counts from something).

import type { MapSiteView, OutpostKind, Service } from "$lib/bindings";
import {
  gap,
  gm,
  isBody,
  isMoon,
  isRestStop,
  km,
  moonsOf,
  nearestMarker,
  nextTo,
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
import type { LayerId, Stop } from "./layers";
import { GROUP, SYSTEM, TRIP, focusOf, home, listOf, type At } from "./nav";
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
}
export interface Section {
  id: string;
  title: string;
  /** What its values count from, or how many it has. */
  note: string;
  rows: Row[];
  /** Shows a few until asked for all. */
  folds: boolean;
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
  sections: Section[];
  /** The body the panel is about. */
  body: Node | null;
  /** On its globe: how many of each kind of outpost it has. */
  kinds: { kind: OutpostKind; n: number }[];
  /** The planet has a surface to go down to. */
  surface: boolean;
  /** Floor plans of this system's places. */
  sites: MapSiteView[];
}
export interface PanelWish {
  atlas: Atlas;
  at: At;
  here: Node | null;
  trip: { title: string; stops: Stop[]; jumps: number } | null;
  kind: OutpostKind | "";
  sites: MapSiteView[];
}

const count = (n: number, one: string, many = `${one}s`): Figure => ({ value: String(n), label: n === 1 ? one : many });
const byDistance = (from: (n: Node) => number) => (a: Node, b: Node) => from(a) - from(b) || a.name.localeCompare(b.name);
const off = (n: Node) => len(n.off ?? n.pos);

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
  const common = { key, body: null, kinds: [], surface: false, sites: [] };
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
  if (key !== SYSTEM && body) return { ...common, ...bodyPanel(w, s, body, root) };
  return { ...common, ...systemPanel(w, s), sites: w.sites.filter((x) => x.system === s.name) };
}

function row(node: Node, value: string, small = ""): Row {
  return { node, name: shortName(node), value, small };
}

function systemPanel(w: PanelWish, s: System): Omit<Panel, "key" | "body" | "kinds" | "surface" | "sites"> {
  const fromStar = byDistance((n) => len(n.pos));
  const star = (l: Node[]) => [...l].sort(fromStar).map((n) => row(n, gm(len(n.pos))));
  const sections: Section[] = [
    { id: "planets", title: "Planets", note: "from the star", rows: star(s.planets), folds: false },
    { id: "gates", title: "Jump points", note: "", rows: star(s.places.filter((p) => p.kind === "gateway")), folds: false },
    { id: "stops", title: "Rest stops", note: "", rows: star(s.free.filter(isRestStop)), folds: true },
    { id: "towns", title: "Cities and stations", note: "", rows: star(s.free.filter((p) => p.kind === "city" || (p.kind === "station" && !p.point))), folds: true },
    { id: "rocks", title: rocksOf(s.name), note: "", rows: star(s.free.filter((p) => p.kind === "rock")), folds: true },
  ];
  const towns = s.places.filter((p) => p.kind === "city" || p.kind === "station").length;
  return {
    title: s.name,
    sub: "System",
    figures: [count(s.planets.length, "planet"), count(s.bodies.length - s.planets.length, "moon"), count(towns, "city or station", "cities and stations")],
    crumbs: w.trip ? [{ name: "Your trip", to: home(s.name) }] : [],
    sections: sections.filter((x) => x.rows.length),
  };
}

function bodyPanel(w: PanelWish, s: System, body: Node, root: Crumb): Omit<Panel, "key" | "sites"> {
  const { atlas, at } = w;
  const globe = !!focusOf(atlas, at)?.globe;
  const kids = [...(s.kids.get(body.id) ?? [])].sort(byDistance(off));
  const moons = kids.filter(isMoon);
  const outposts = outpostsOf(s, body).sort((a, b) => a.name.localeCompare(b.name));
  /** How high over the ground; next to nothing says nothing. */
  const height = (n: Node) => {
    const up = off(n) * 1e6 - body.radius;
    return n.kind === "city" && up < 20 ? "On the ground" : up > 60 ? gm(up / 1e6) : "";
  };
  const sections: Section[] = [];
  const put = (id: string, title: string, note: string, rows: Row[], folds = true) => {
    if (rows.length) sections.push({ id, title, note, rows, folds });
  };
  const from = `from ${body.name}`;
  if (!globe) put("moons", "Moons", from, moons.map((n) => row(n, gm(off(n)))), false);
  put("towns", "Cities and stations", "above ground", kids.filter((n) => n.kind === "city" || n.kind === "station").map((n) => row(n, height(n), kindName(n))), false);
  if (globe) {
    for (const k of OUTPOSTS) {
      const of = outposts.filter((n) => n.outpost === k);
      if (!w.kind || w.kind === k) put(k, OUTPOST[k].many, String(of.length), of.map((n) => row(n, "")));
    }
    put("arrays", "Comm arrays", "above ground", kids.filter((n) => n.kind === "array").map((n) => row(n, height(n))));
  } else {
    const d = (n: Node) => len(sub(n.pos, body.pos));
    put("stops", "Rest stops", from, s.places.filter((n) => isRestStop(n) && n.around === body.id).sort(byDistance(d)).map((n) => row(n, gm(d(n))))); // prettier-ignore
    put("rocks", rocksOf(s.name), from, kids.filter((n) => n.kind === "rock").map((n) => row(n, gm(off(n)))));
  }
  const planet = upOf(atlas, body);
  const figures = [...fromYou(atlas, w.here, body), { value: km(body.radius), label: "radius" }];
  if (moons.length && !globe) figures.push(count(moons.length, "moon"));
  else if (outposts.length) figures.push(count(outposts.length, "outpost"));
  return {
    title: body.name,
    sub: planet ? `Moon of ${planet.name}` : `Planet in ${s.name}`,
    figures,
    crumbs: [root, ...(planet ? [{ name: planet.name, to: { ...home(s.name), sel: planet.id } }] : [])],
    sections,
    body,
    kinds: globe ? OUTPOSTS.map((kind) => ({ kind, n: outposts.filter((x) => x.outpost === kind).length })).filter((k) => k.n) : [],
    surface: !globe && outposts.length > 0,
  };
}

function groupPanel(w: PanelWish, s: System, root: Crumb): Omit<Panel, "key" | "body" | "kinds" | "surface" | "sites"> {
  const { nodes, up, what } = w.at.group!;
  const body = up ? (s.nodes.get(up) ?? null) : null;
  const planet = body && upOf(w.atlas, body);
  const ground = nodes[0].kind === "outpost";
  const far = !ground && !!body;
  const nearest = w.here && Math.min(...nodes.flatMap((n) => gap(w.atlas, w.here!, n) ?? []));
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
      sections: [{ id: GROUP, title: "Places", note: known ? "from you" : "", rows: sorted.map((n) => row(n, Number.isFinite(away.get(n)) ? gm(away.get(n)!) : "", at(n))), folds: false }],
    };
  }
  return {
    title: `${nodes.length} ${ground ? "places" : rocksOf(s.name).toLowerCase()}`,
    sub: body ? `${ground ? "On" : "Around"} ${body.name}` : `In ${s.name}`,
    figures: [
      ...(nearest !== null && Number.isFinite(nearest) ? [{ value: gm(nearest), label: "from you" }] : []),
      ...(ground ? [{ value: nearestMarker(middleOf(nodes.map((n) => n.off!))), label: "nearest marker" }] : []),
    ],
    crumbs,
    sections: [{ id: GROUP, title: ground ? "Places" : "Bases", note: far ? `from ${body.name}` : "", rows, folds: false }],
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

export function detailOf(atlas: Atlas, n: Node, key: string, here: Node | null): Detail {
  const s = systemOf(atlas, n);
  const up = upOf(atlas, n);
  const figures = fromYou(atlas, here, n);
  if (n.kind === "outpost" && n.off) figures.push({ value: nearestMarker(n.off), label: "nearest marker" });
  else if (!up) figures.push({ value: gm(len(n.pos)), label: "from the star" });
  else if (n.kind !== "city" && key !== up.id) figures.push({ value: gm(off(n)), label: `from ${up.name}` });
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

// ── On hover ────────────────────────────────────────────────────────────────

export interface Tip {
  title: string;
  sub: string;
  figures: Figure[];
  /** What there is at the place itself. */
  services: Service[];
  facts: Fact[];
  /** Facts left out. */
  more: number;
}
const FACTS = 4;

/** What a place is, in short. `of` are the places its marks stand for: with a
 *  planet's it says where around it each of them is. */
export function tipOf(atlas: Atlas, n: Node, title: string, of: Node[], here: Node | null, facts: (n: Node) => Fact[], services: Service[] = []): Tip {
  const s = systemOf(atlas, n);
  const up = upOf(atlas, n);
  const beside = nextTo(s, n);
  const kind = n.kind === "marker" ? "Orbital marker" : kindName(n);
  const what = isMoon(n) && up ? `Moon of ${up.name}` : up ? `${kind} ${n.kind === "city" || n.kind === "outpost" ? "on" : "at"} ${up.name}` : beside ? `${kind} near ${beside.name}` : kind;
  const figures: Figure[] = [];
  if (!n.group && n.kind !== "marker") {
    figures.push(...fromYou(atlas, here, n));
    const moons = isBody(n) ? moonsOf(s, n).length : 0;
    if (moons) figures.push(count(moons, "moon"));
    else if (beside) figures.push({ value: gm(len(apart(n, beside))), label: `from ${beside.name}` });
    else if (!up) figures.push({ value: gm(len(n.pos)), label: "from the star" });
    else if (n.kind !== "city" && n.kind !== "outpost") figures.push({ value: gm(off(n)), label: `from ${up.name}` });
  }
  const all = [...(n.group || n.kind === "marker" ? [] : facts(n)).map((f) => ({ ...f, small: "" })), ...of.filter((x) => x.id !== n.id).flatMap((x) => facts(x).map((f) => ({ ...f, small: shortName(x) })))];
  // The same at several places is one fact, where it has no value to tell.
  const lines: Fact[] = [];
  for (const f of all) {
    const same = f.value || !f.small ? undefined : lines.find((l) => l.layer === f.layer && l.name === f.name && l.small && !l.value);
    if (same) same.small += `, ${f.small}`;
    else lines.push(f);
  }
  const most = lines.length > FACTS + 1 ? FACTS : FACTS + 1;
  return { title, sub: what, figures, services, facts: lines.slice(0, most), more: Math.max(0, lines.length - most) };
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
