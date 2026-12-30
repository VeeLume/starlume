// What Ctrl+K finds besides pages: ships, what you own, items, contracts,
// places, blueprints, plans and ores. Every kind comes from the store its
// page reads (frontend rule "stores own data"), filled by the first search
// and again when the build changed, or keeps the names alone where the whole
// records are large; nothing here goes online. A kind whose
// module is off is not searched: there is no page to open it on.

import { Hammer, MapPin, Package, Pickaxe, Rocket, ScrollText, Search, Target } from "lucide-svelte";
import type { Found } from "@veelume/ui";
import { commands, type ShipRowView } from "$lib/bindings";
import { lookOf } from "$lib/catalog/look";
import { fmtN, found, hasSource, shelfOf, wordsOf, type Shelved } from "$lib/catalog/model";
import { ancestors, areaOf, container, isBricked, isItem, type ItemNode, type Node, type ShipNode } from "$lib/components/items/model/tree";
import { restName, shortName, type Atlas } from "$lib/maps/star/atlas";
import { whereabouts } from "$lib/maps/star/panel";
import { finds } from "$lib/maps/model";
import { recipesOf } from "$lib/modules/crafting/browse";
import { missionTitle } from "$lib/modules/contracts/model";
import { findSettings } from "$lib/settingsNav";
import { dataStore, ensureChannel } from "$lib/state/data.svelte";
import { itemCatalog, loadItemCatalog } from "$lib/state/itemCatalog.svelte";
import { itemsStore, loadFinder, loadItems } from "$lib/state/items.svelte";
import { layerStore } from "$lib/state/mapLayers.svelte";
import { loadAtlas, loadMapSites, mapStore } from "$lib/state/maps.svelte";
import { loadMiningAreas, loadMiningCatalog, miningStore, miningUi } from "$lib/state/mining.svelte";
import { loadBoard, plansStore } from "$lib/state/plans.svelte";
import { settingsStore } from "$lib/state/settings.svelte";
import { loadShips, openShip, shipsStore } from "$lib/state/ships.svelte";
import { sentence } from "$lib/text";
import { best, holds, together } from "./match";
import { openAsked } from "./open.svelte";

/** Of each kind; a last row leads to the rest. */
const MOST = 5;

type Icon = Found["icon"];

const to = (path: string, address: Record<string, string>) => {
  const href = `${path}?${new URLSearchParams(Object.entries(address).filter(([, v]) => v))}`;
  return () => void openAsked(href);
};
const hit = (kind: string, id: string, label: string, detail: string | null | undefined, icon: Icon, onpick: () => void): Found => ({
  key: `${kind}:${id}`,
  label,
  detail: detail ?? undefined,
  icon,
  kind,
  onpick,
});
const rest = (kind: string, n: number, onpick: () => void): Found[] => (n > MOST ? [hit(kind, "rest", `Show all ${fmtN(n)}`, null, Search, onpick)] : []);

// ── Filling the stores ──────────────────────────────────────────────────────

/** Typing asks again before the first answer is in: one read serves both. */
const running = new Map<string, Promise<unknown>>();
function once(key: string, load: () => Promise<unknown>): Promise<unknown> {
  let run = running.get(key);
  if (!run) {
    run = load().finally(() => running.delete(key));
    running.set(key, run);
  }
  return run;
}
/** The build each kind was read from last. */
const readFrom = new Map<string, string>();
async function fresh(kind: string, channel: string, has: boolean, load: () => Promise<unknown>): Promise<void> {
  const s = dataStore.statuses.find((x) => x.channel === channel);
  const build = `${channel}|${s?.version}|${s?.build_id}`;
  if (has && readFrom.get(kind) === build) return;
  await once(`${kind}|${build}`, load);
  readFrom.set(kind, build);
}

// ── The kinds ───────────────────────────────────────────────────────────────

/** Without its maker, which only some ships have in their name. */
function bare(s: ShipRowView): string {
  const maker = s.manufacturer?.split(" ")[0];
  return maker && s.name.startsWith(`${maker} `) ? s.name.slice(maker.length + 1) : s.name;
}
async function ships(channel: string, q: string): Promise<Found[]> {
  await fresh("ships", channel, !!shipsStore.ships, () => loadShips(channel));
  // A hull before its editions; "Drake Cutlass Black" is as good as "Cutlass Black".
  const rows = Map.groupBy(shipsStore.ships ?? [], (s) => !s.base);
  const find = (list: ShipRowView[] = []) => best(list, q, bare, (s) => holds(`${s.name} ${s.manufacturer ?? ""} ${s.role ?? ""} ${s.career ?? ""}`, q));
  const hulls = find(rows.get(true));
  // Some editions are in the game twice under one name.
  const hits = together([...hulls, ...find(rows.get(false))], (s) => s.name).map(([s]) => s);
  const open = (guid: string) => () => {
    openShip(guid);
    void openAsked("/ships");
  };
  return [
    ...hits.slice(0, MOST).map((s) => hit("Ships", s.guid, s.name, s.manufacturer, Rocket, open(s.guid))),
    // The list has an edition on its hull's page, not in a row.
    ...rest("Ships", hulls.length, to("/ships", { tab: "ships", q })),
  ];
}

/** "At Lorville", "12 on you", "In 3 places". */
function whereOwned(nodes: Node[], n: number): string {
  const areas = [...new Set(nodes.map((x) => areaOf(x) ?? ancestors(x)[0]))];
  const count = n > 1 ? `${fmtN(n)} ` : "";
  if (areas.length > 1) return sentence(`${count}in ${areas.length} places`);
  const [a] = areas;
  if (a.type === "place" && a.level === "area") {
    if (a.area === "carried") return sentence(`${count}on you`);
    if (a.area === "adrift") return sentence(`${count}${a.name.toLowerCase().startsWith("left") ? `l${a.name.slice(1)}` : `left in space near ${a.parent?.name ?? ""}`}`);
    return sentence(`${count}at ${a.parent?.type === "place" && a.parent.level === "station" ? a.parent.name : a.name}`);
  }
  return a.name;
}
async function owned(channel: string, q: string): Promise<Found[]> {
  // My Items watches for a new inventory only while it is open.
  await once("inventory", loadItems);
  const at = itemsStore.summary?.fetched_at ?? null;
  if (at === null) return [];
  await fresh("owned", channel, itemsStore.finder?.fetched_at === at, () => loadFinder(channel));
  const tree = itemsStore.tree;
  if (!tree) return [];
  const nameOf = (n: ItemNode | ShipNode) => (isItem(n) && n.item.resource ? n.item.resource.name : n.name);
  const all: (ItemNode | ShipNode)[] = [...tree.ships, ...tree.items].filter((n) => !isBricked(n));
  const groups = together(best(all, q, nameOf), (n) => `${n.type}:${nameOf(n)}`);
  const row = (nodes: (ItemNode | ShipNode)[]): Found => {
    const [n] = nodes;
    const name = nameOf(n);
    if (n.type === "ship") {
      const go: Record<string, string> = nodes.length > 1 ? { view: "ships", q: name } : { view: "ships", at: n.id, sel: n.id };
      return hit("My Items", n.id, name, whereOwned(nodes, nodes.length), Rocket, to("/items", go));
    }
    const icon = lookOf(shelfOf(n.item.kind.item_type).name).icon;
    if (n.item.resource) return hit("My Items", n.id, name, whereOwned(nodes, 1), icon, to("/items", { view: "res", q: name }));
    const holders = new Set(nodes.map((x) => container(x) ?? tree.root));
    const go: Record<string, string> = holders.size > 1 ? { q: name } : { at: [...holders][0].id, sel: n.id };
    const count = nodes.reduce((sum, x) => sum + (isItem(x) ? x.item.stack : 1), 0);
    return hit("My Items", n.id, name, whereOwned(nodes, count), icon, to("/items", go));
  };
  return [...groups.slice(0, MOST).map(row), ...rest("My Items", groups.length, to("/items", { q }))];
}

async function items(channel: string, q: string): Promise<Found[]> {
  // Reads again only with another build or other prices.
  await once(`items|${channel}`, () => loadItemCatalog(channel));
  const words = wordsOf(q);
  const all = itemCatalog.items ?? [];
  const find = (list: Shelved[]) => best(list, q, (x) => x.item.name, (x) => found(x, words));
  // Colourways are one row there, too.
  const family = (x: Shelved) => x.item.family;
  const known = together(find(all.filter((x) => hasSource(x, ""))), family);
  const seen = new Set(known.map((g) => family(g[0])));
  const others = together(find(all.filter((x) => !hasSource(x, "") && !seen.has(family(x)))), family);
  const row = (group: Shelved[]): Found => {
    const x = group.find((g) => !g.item.label) ?? group[0];
    const icon = lookOf(x.shelf.name).icon;
    if (group.length === 1) return hit("Items", x.key, x.item.name, x.shelf.one, icon, to("/catalog", { sel: x.key }));
    return hit("Items", x.key, x.item.familyName, `${group.length} colourways`, icon, to("/catalog", { sel: x.key, q: x.item.familyName }));
  };
  return [...[...known, ...others].slice(0, MOST).map(row), ...rest("Items", known.length, to("/catalog", { q }))];
}

/** Without the game's marks for its own text. */
const plain = (text: string) => text.replace(/<\/?EM\d>/g, "").replace(/\\n/g, " ").trim();
interface Contract {
  id: string;
  title: string;
  faction: string;
}
/** Not the page's own list: that is megabytes, and only this much is searched. */
let _contracts: Contract[] | null = null;
async function contracts(channel: string, q: string): Promise<Found[]> {
  await fresh("contracts", channel, !!_contracts, async () => {
    const all = await commands.dataMissions(channel);
    _contracts = all.status === "ok" ? all.data.map((m) => ({ id: m.mission_id, title: missionTitle(m), faction: m.faction?.name ?? "" })) : null;
  });
  const hits = best(_contracts ?? [], q, (m) => plain(m.title), (m) => holds(`${m.title} ${m.faction}`, q));
  const groups = together(hits, (m) => `${m.title}|${m.faction}`);
  const row = (group: Contract[]): Found => {
    const [m] = group;
    const go: Record<string, string> = group.length === 1 ? { open: m.id, q: m.title } : { q: m.title, faction: m.faction };
    return hit("Contracts", m.id, plain(m.title), m.faction || null, ScrollText, to("/contracts", go));
  };
  return [...groups.slice(0, MOST).map(row), ...rest("Contracts", hits.length, to("/contracts", { q }))];
}

async function places(channel: string, q: string): Promise<Found[]> {
  await Promise.all([fresh("atlas", channel, !!mapStore.atlas, () => loadAtlas(channel)), once("sites", loadMapSites)]);
  const atlas: Atlas | null = mapStore.atlas;
  if (!atlas) return [];
  const nodes = [...atlas.nodes.values()].filter((n) => n.kind !== "marker");
  const hits = best(nodes, q, (n) => n.name, (n) => holds(`${shortName(n)} ${restName(n)} ${whereabouts(atlas, n)}`, q));
  const sites = best(mapStore.sites, q, (s) => s.name, (s) => finds(q, s.name, s.part, s.group, s.near));
  return [
    ...hits.slice(0, MOST).map((n) => hit("Places", n.id, n.name, whereabouts(atlas, n), MapPin, to("/map", { place: n.id }))),
    ...sites.slice(0, MOST).map((s) => hit("Floor maps", s.id, s.name, s.part ?? s.near, MapPin, to("/map", { in: s.system, at: s.id }))),
  ];
}

let _recipes: ReturnType<typeof recipesOf> | null = null;
async function blueprints(channel: string, q: string): Promise<Found[]> {
  await fresh("blueprints", channel, !!_recipes, async () => {
    const all = await commands.craftingBlueprints(channel);
    _recipes = all.status === "ok" ? recipesOf(all.data) : null;
  });
  const hits = best(_recipes ?? [], q, (r) => r.title, (r) => holds(r.names, q));
  return [
    ...hits.slice(0, MOST).map((r) => hit("Blueprints", r.key, r.title, r.kind, Hammer, to("/crafting", { sel: r.key }))),
    ...rest("Blueprints", hits.length, to("/crafting", { q })),
  ];
}

async function plans(channel: string, q: string): Promise<Found[]> {
  if (!plansStore.board(channel)) await once(`plans|${channel}`, () => loadBoard(channel));
  return best(plansStore.board(channel)?.plans ?? [], q, (p) => p.name || p.title, (p) => holds(`${p.name} ${p.title}`, q))
    .slice(0, MOST)
    .map((p) => {
      const tab = p.done ? "done" : p.parked ? "bookmarks" : "active";
      return hit("Plans", p.id, p.name || p.title, p.name.includes(p.title) ? null : p.title, Target, to("/plans", { tab, plan: p.id }));
    });
}

async function ores(channel: string, q: string): Promise<Found[]> {
  await fresh("ores", channel, !!miningStore.catalog && !!miningStore.areas, () => Promise.all([loadMiningCatalog(channel), loadMiningAreas(channel)]));
  return best(layerStore.ores, q, (o) => o.name)
    .slice(0, MOST)
    .map((o) =>
      hit("Ores", o.id, o.name, "Rock finder", Pickaxe, () => {
        Object.assign(miningUi, { view: "find", mode: "ore", ore: o.id });
        void openAsked("/mining");
      }),
    );
}

const KINDS: { module?: string; find: (channel: string, q: string) => Promise<Found[]> }[] = [
  { module: "ships", find: ships },
  { module: "items", find: owned },
  { find: items },
  { module: "contracts", find: contracts },
  { find: places },
  { module: "crafting", find: blueprints },
  { module: "plans", find: plans },
  { module: "mining", find: ores },
];

/** For the kit's palette, which has the pages itself. */
export async function findContent(query: string): Promise<Found[]> {
  const channel = await ensureChannel();
  const on = settingsStore.current?.enabled_modules ?? [];
  const kinds = channel ? KINDS.filter((k) => !k.module || on.includes(k.module)) : [];
  // One that fails takes nothing from the others.
  const hits = await Promise.all(
    kinds.map((k) =>
      k.find(channel!, query).catch((e: unknown): Found[] => {
        console.error(`Ctrl+K: ${k.find.name}`, e);
        return [];
      }),
    ),
  );
  return [...hits.flat(), ...findSettings(query)];
}
