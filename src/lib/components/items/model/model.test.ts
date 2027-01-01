import { describe, expect, it } from "vitest";
import type { ItemKindView, LoadoutSlotView, OwnedItemView, PlaceView, ShipView } from "$lib/bindings";
import { armourSets, isFull, isKitted, kindOf, kitOf, partOf, shortPartName } from "./classify";
import { avgIngredientQuality, statDeltas } from "./crafted";
import { differencesOf, partsOf, reportedTypes } from "./loadout";
import { fittedBy, groupRows, isGear, modelOf, ownedItems, rowsOf, searchText, standText, standsOf } from "./owned";
import { atText, bySystem, findSpots, isAt, pickedPlace, placesOf, type Heavens } from "./places";
import { amountOf, groupMaterials, materials, scu } from "./resources";
import { shipsOf } from "./ships";
import { buildTree, container, isFolder, pathLabel, stowed, units, type ItemNode, type Node } from "./tree";

// ── Fixtures ────────────────────────────────────────────────────────────────

let next = 1;
const kind = (name: string, item_type: string, sub_type = "UNDEFINED", guid = name): ItemKindView => ({
  guid,
  name,
  item_type,
  sub_type,
  size: 1,
  grade: 1,
});
const NB = { name: "New Babbage", parents: ["microTech", "Stanton"], key: "nb" };
const storage = (p = NB): PlaceView => ({ ...p, kind: "storage" });
const hangar = (p = NB): PlaceView => ({ ...p, kind: "hangar" });
const ON_YOU: PlaceView = { name: "On you", parents: [], kind: "carried", key: "" };

function item(k: ItemKindView, o: Partial<OwnedItemView> = {}): OwnedItemView {
  return {
    geid: String(next++),
    kind: k,
    place: storage(),
    holders: [],
    fitted: false,
    ownership: "owned",
    stack: 1,
    ammo: null,
    resource: null,
    crafted: null,
    stock: null,
    set: null,
    ...o,
  };
}
const holder = (i: OwnedItemView | ShipView) => ({
  geid: i.geid!,
  name: i.kind.name,
  item_type: i.kind.item_type,
});
function ship(name: string, o: Partial<ShipView> = {}): ShipView {
  return {
    key: `urn:${name}`,
    kind: kind(name, "NOITEM_Vehicle"),
    geid: String(next++),
    place: hangar(),
    holders: [],
    ownership: "owned",
    source: "pledge",
    rental_expiry: null,
    fitted: [],
    stock: null,
    saved: null,
    ...o,
  };
}
const slot = (path: string[], k: ItemKindView | null): LoadoutSlotView => ({ path, item: k });
const node = (t: ReturnType<typeof buildTree>, i: OwnedItemView | ShipView) =>
  t.byId.get("geid" in i && "key" in i ? `ship:${(i as ShipView).key}` : `item:${i.geid}`) as Node;

// ── Tree ────────────────────────────────────────────────────────────────────

describe("tree", () => {
  it("folds storage and hangar at one place into one location, hangar first", () => {
    const a = item(kind("Rifle", "WeaponPersonal"));
    const s = ship("Golem");
    const t = buildTree([a], [s]);
    const loc = node(t, a).parent!.parent!;
    expect(loc.name).toBe("New Babbage");
    expect(loc.kids.map((k) => k.name)).toEqual(["Personal hangar", "Storage"]);
    // One system: its planets sit straight under Everywhere.
    expect(pathLabel(node(t, a))).toBe("microTech › New Babbage › Storage › Rifle");
    expect(t.root.kids.map((k) => k.name)).toEqual(["microTech"]);
  });

  it("puts what was left in space under its planet, after the locations", () => {
    const area18 = { name: "Area18", parents: ["ArcCorp", "Stanton"], key: "a18" };
    const left = item(kind("Crate", "Misc"), { place: { name: "ArcCorp", parents: ["Stanton"], kind: "adrift", key: "arc" } });
    const there = item(kind("Rifle", "WeaponPersonal"), { place: storage(area18) });
    const t = buildTree([left, there], []);
    const arc = t.root.kids.find((k) => k.name === "ArcCorp")!;
    expect(arc.kids.map((k) => k.name)).toEqual(["Area18", "Left in space"]);
  });

  it("hangs items under their nearest holder, and carried items under On you", () => {
    const s = ship("Golem");
    const locker = item(kind("Locker", "InventoryContainer"), { place: hangar(), holders: [holder(s)] });
    const gun = item(kind("Pistol", "WeaponPersonal"), { place: hangar(), holders: [holder(s), holder(locker)] });
    const scope = item(kind("Scope", "WeaponAttachment", "IronSight"), {
      place: hangar(),
      holders: [holder(s), holder(locker), holder(gun)],
      fitted: true,
    });
    const pack = item(kind("Backpack", "Char_Armor_Backpack"), { place: ON_YOU });
    const t = buildTree([scope, gun, locker, pack], [s]);
    expect(node(t, scope).parent).toBe(node(t, gun));
    expect(isFolder(node(t, gun))).toBe(false); // a rifle with a scope is no folder
    expect(container(node(t, scope))).toBe(node(t, locker));
    expect(stowed(node(t, s), () => true).map((n) => n.name).sort()).toEqual(["Locker", "Pistol"]);
    expect(t.root.kids[0].name).toBe("On you");
    expect(units(t.root, () => true)).toBe(4);
  });

  it("files ships outside every stash under the virtual groups, bricked ones nowhere", () => {
    const away = ship("Hornet", { place: null });
    const never = ship("Cutlass", { place: null, geid: null });
    const gone = ship("Aurora", { place: null, ownership: "bricked" });
    const t = buildTree([], [away, never, gone]);
    expect(t.away.kids.map((k) => k.name)).toEqual(["Hornet"]);
    expect(t.unspawned.kids.map((k) => k.name)).toEqual(["Cutlass"]);
  });
});

// ── Classification ─────────────────────────────────────────────────────────

describe("classify", () => {
  it("files tools the game calls weapons as tools", () => {
    expect(kindOf(kind("ParaMed", "WeaponPersonal", "Small"))).toBe("Medical and tools");
    const pistol = kind("Arclight Pistol", "WeaponPersonal", "Small");
    expect(kindOf(pistol)).toBe("Weapons");
    expect(partOf(pistol, "Weapons")).toBe("Pistols");
  });

  it("files ship parts by what one looks for", () => {
    const of = (type: string) => kindOf(kind("X", type));
    expect(["Shield", "WeaponGun", "Turret", "WeaponMining", "LifeSupportGenerator", "Paints"].map(of)).toEqual([
      "Shields",
      "Ship weapons",
      "Missiles and mounts",
      "Mining and salvage",
      "Other ship parts",
      "Paints",
    ]);
  });

  it("folds armour into sets with their weight and owned pieces", () => {
    const pieces = ["Helmet", "Core", "Arms", "Legs"].map((p, i) =>
      item(kind(`ADP Armor ${p} Black`, ["Char_Armor_Helmet", "Char_Armor_Torso", "Char_Armor_Arms", "Char_Armor_Legs"][i], "Heavy")),
    );
    const sets = armourSets(buildTree(pieces, []).items);
    expect(sets).toHaveLength(1);
    expect(sets[0].name).toBe("ADP Black");
    expect(sets[0].weight).toBe("Heavy");
    expect(sets[0].got).toBe(4);
  });

  it("groups by the game data's set, which says what makes it full", () => {
    const set = { key: "vgl_flightsuit_05_01_01:-", name: "Tailwind Flight Kruger", pieces: ["Helmet", "Undersuit"] };
    const sets = armourSets(
      buildTree(
        [
          item(kind("Tailwind Flight Helmet Kruger", "Char_Armor_Helmet", "Helmet"), { set }),
          item(kind("Tailwind Flight Suit Kruger", "Char_Armor_Undersuit"), { set }),
        ],
        [],
      ).items,
    );
    expect(sets).toHaveLength(1);
    expect(sets[0].name).toBe("Tailwind Flight Kruger");
    expect(sets[0].full).toEqual(["Helmet", "Undersuit"]);
    expect(isFull(sets[0])).toBe(true);
  });

  it("marks a weapon's attachments stock or added against its own stock loadout", () => {
    const mag = kind("P4-AR Magazine", "WeaponAttachment", "Magazine");
    const scope = kind("Myers (4x Telescopic)", "WeaponAttachment", "IronSight");
    const rifle = item(kind("P4-AR", "WeaponPersonal"), { stock: [slot(["magazine_attach"], mag)] });
    const parts = [mag, scope].map((k) => item(k, { holders: [holder(rifle)], fitted: true }));
    const t = buildTree([rifle, ...parts], []);
    const kit = kitOf(node(t, rifle));
    expect(kit.map((k) => [k.slot, k.state])).toEqual([
      ["Optic", "added"],
      ["Magazine", "stock"],
    ]);
    expect(isKitted(node(t, rifle))).toBe(true);
    expect(shortPartName(scope.name)).toBe("Myers 4x");
  });

  it("leaves a looted weapon's kit as fitted (stock unknown)", () => {
    const rifle = item(kind("Looted", "WeaponPersonal"));
    const mag = item(kind("Mag", "WeaponAttachment", "Magazine"), { holders: [holder(rifle)], fitted: true });
    const t = buildTree([rifle, mag], []);
    expect(kitOf(node(t, rifle))[0].state).toBe("fitted");
    expect(isKitted(node(t, rifle))).toBe(false); // a magazine alone isn't a kit
  });
});

// ── Resources ───────────────────────────────────────────────────────────────

describe("resources", () => {
  const res = (name: string, type: string, quality: number, scu: number, stack: number, place = storage()) =>
    item(kind(name, type, type === "Cargo" ? "Cargo" : "Harvestable"), {
      resource: { name, quality, scu },
      stack,
      place,
    });

  it("measures bulk in SCU and pieces by count, never mixed", () => {
    const t = buildTree([res("Iron", "Cargo", 325, 4, 2), res("Glacosite", "Misc", 567, 0.001, 4)], []);
    const [iron, glac] = t.items as ItemNode[];
    expect(amountOf(iron)).toBe(8);
    expect(amountOf(glac)).toBe(4);
    expect([0.027, 0.004, 12.34, 0].map(scu)).toEqual(["0.03", "<0.01", "12.3", "0.00"]);
  });

  it("folds stacks per material with its best quality and what is 500 or better", () => {
    const t = buildTree([res("Glacosite", "Misc", 972, 0.001, 2), res("Glacosite", "Misc", 410, 0.001, 3)], []);
    const [m] = materials(t.items);
    expect(m.total).toBe(5);
    expect(m.best).toBe(972);
    expect(m.good).toBe(2);
    expect(materials(t.items, 500)[0].total).toBe(2);
  });

  it("keeps boxes and pieces of one material apart, the best quality first", () => {
    const t = buildTree([res("Iron", "Cargo", 325, 3, 1), res("Gold", "Cargo", 874, 1, 1), res("Iron", "Misc", 900, 0.001, 2)], []);
    expect(groupMaterials(materials(t.items), "best").map((g) => [g.label, g.list.map((m) => `${m.name} ${m.total}`)])).toEqual([
      ["In boxes", ["Gold 1", "Iron 3"]],
      ["Picked by hand", ["Iron 2"]],
    ]);
  });
});

// ── Crafted ─────────────────────────────────────────────────────────────────

describe("crafted", () => {
  it("folds the recoil trio and the temperature pair, and judges each roll", () => {
    const d = statDeltas({
      ingredients: [],
      properties: [
        { crc: 1, name: "Recoil Kick", factor: 0.7, factor_up_is_better: false },
        { crc: 2, name: "Recoil Handling", factor: 0.7, factor_up_is_better: false },
        { crc: 3, name: "Impact Force", factor: 1.148, factor_up_is_better: true },
        { crc: 4, name: "Min Temp", factor: 0.924, factor_up_is_better: true },
        { crc: 5, name: "Max Temp", factor: 0.924, factor_up_is_better: true },
        { crc: 6, name: "Reload Speed", factor: 1.1, factor_up_is_better: null },
      ],
    });
    expect(d).toEqual([
      { name: "Recoil", pct: -30, good: 1 },
      { name: "Impact Force", pct: 14.8, good: 1 },
      { name: "Temp. range", pct: -7.6, good: -1 },
      { name: "Reload Speed", pct: 10, good: 0 },
    ]);
  });

  it("averages resource ingredient quality by amount, leaving item counts out", () => {
    const q = avgIngredientQuality({
      ingredients: [
        { kind: "resource", name: "Taranite", quality: 800, amount: 60000 },
        { kind: "resource", name: "Iron", quality: 400, amount: 20000 },
        { kind: "item", name: "Hadanite", quality: 100, amount: 1 },
      ],
      properties: [],
    });
    expect(q).toBe(700);
  });
});

// ── What is on a ship ───────────────────────────────────────────────────────

describe("loadout", () => {
  const gun = kind("FR-76", "WeaponGun");
  const other = kind("CF-337", "WeaponGun");
  const gimbal = kind("VariPuck", "Turret");
  const missile = kind("Ignite II", "Missile");
  const blade = kind("Flight Blade", "FlightController");
  const fit = (port: string, k: ItemKindView, depth = 0) => ({ geid: `${port}${k.name}`, port, depth, kind: k });
  const all = new Set(["WeaponGun", "Turret", "Missile", "Shield"]);

  it("says what you changed and what it came with there", () => {
    const s = ship("Hornet", {
      stock: [slot(["left"], gun), slot(["right"], gun)],
      saved: [slot(["left"], other), slot(["right"], gun)],
      fitted: [fit("left", other), fit("right", gun)],
    });
    expect(partsOf(s, all).map((p) => [p.part.name, p.n, p.changed, p.instead?.name])).toEqual([
      ["CF-337", 1, true, "FR-76"],
      ["FR-76", 1, false, undefined],
    ]);
    expect(differencesOf(s, all)).toEqual([]);
  });

  it("names what is missing and what is there instead", () => {
    const s = ship("Hornet", { stock: [slot(["left"], gun), slot(["right"], gun)], fitted: [fit("left", other)] });
    expect(differencesOf(s, all)!.map((d) => [d.saved.name, d.fitted?.name ?? null, d.n])).toEqual([
      ["FR-76", "CF-337", 1],
      ["FR-76", null, 1],
    ]);
  });

  it("takes two parts that swapped their ports for no difference", () => {
    const s = ship("Hornet", { stock: [slot(["left"], gun), slot(["right"], other)], fitted: [fit("left", other), fit("right", gun)] });
    expect(differencesOf(s, all)).toEqual([]);
  });

  it("does not miss what the stash never holds, nor spent missiles", () => {
    const s = ship("Hornet", { stock: [slot(["fc"], blade), slot(["rack"], missile), slot(["left"], gun)], fitted: [fit("left", gun)] });
    expect(differencesOf(s, reportedTypes([s]))).toEqual([]);
    expect(differencesOf(s, all)).toEqual([]);
    // The blade is on it all the same.
    expect(partsOf(s, all).map((p) => p.part.name)).toContain("Flight Blade");
  });

  it("looks at a docked ship as one thing", () => {
    const snub = kind("Merlin", "NOITEM_Vehicle");
    const s = ship("Constellation", { stock: [slot(["dock"], snub), slot(["dock", "gun"], gun), slot(["left"], gimbal)], fitted: [fit("left", gimbal)] });
    expect(differencesOf(s, all)!.map((d) => [d.saved.name, d.ship])).toEqual([["Merlin", true]]);
    expect(differencesOf(s, all, new Set([snub.guid]))).toEqual([]);
    expect(partsOf(s, all).map((p) => p.part.name)).toEqual(["VariPuck"]);
  });

  it("says nothing of a ship it cannot read", () => {
    const stock = [slot(["left"], gun)];
    expect(differencesOf(ship("Hornet", { stock }), all)).toBeNull();
    expect(differencesOf(ship("Hornet", { stock, place: null, fitted: [fit("left", other)] }), all)).toBeNull();
    expect(partsOf(ship("Hornet", { stock }), all).map((p) => [p.part.name, p.changed])).toEqual([["FR-76", false]]);
  });
});

// ── Places ──────────────────────────────────────────────────────────────────

const at = (name: string, parents: string[], key = name) => ({ name, parents, key });
const LORVILLE = at("Lorville", ["Hurston", "Stanton"]);
const thing = (p: { name: string; parents: string[]; key: string }, of = storage) => item(kind("Crate", "Misc"), { place: of(p) });

describe("places", () => {
  it("takes the storage and the hangar at one place together, each to pick alone", () => {
    const [a, b, c] = [thing(NB), thing(NB, hangar), thing(LORVILLE)];
    const t = buildTree([b, a, c], []);
    const p = placesOf(t);
    const nb = p.spots.find((s) => s.name === "New Babbage")!;
    expect(nb.areas.map((x) => x.name)).toEqual(["Storage", "Hangar"]);
    const here = (id: string) => t.items.filter((n) => isAt(id, p.of(n))).length;
    expect([here(""), here(nb.id), here(nb.areas[1].id)]).toEqual([3, 2, 1]);
    expect(atText(pickedPlace(p.spots, nb.id)!)).toBe("at New Babbage");
    expect(atText(pickedPlace(p.spots, nb.areas[1].id)!)).toBe("in your New Babbage hangar");
  });

  it("lists a planet's places as one meets them, whatever is in them", () => {
    const places = [
      at("HUR-L2 Faithful Dream Station", ["Hurston", "Stanton"]),
      at("HUR-L1 Green Glade Station", ["Hurston", "Stanton"]),
      at("HDMS-Edmond", ["Aberdeen", "Hurston", "Stanton"]),
      at("Everus Harbor", ["Hurston", "Stanton"]),
      LORVILLE,
    ];
    const sky: Heavens = { of: (key) => (key === "Lorville" ? { planet: "Hurston", kind: "city" } : null), systems: [], planets: () => [], hue: () => "" };
    const t = buildTree([...places.map((p) => thing(p)), thing(places[0]), item(kind("Crate", "Misc"), { place: { ...at("Hurston", ["Stanton"]), kind: "adrift" } })], []);
    const [stanton] = bySystem(placesOf(t, sky).spots, sky);
    expect(stanton.columns.map((c) => c.name)).toEqual(["Hurston"]);
    expect(stanton.columns[0].spots.map((s) => s.name)).toEqual(["Lorville", "Everus Harbor", "HDMS-Edmond", "HUR-L1", "HUR-L2", "Space near Hurston"]);
  });

  it("orders systems and planets as the star map has them, and asks it for a planet the data lacks", () => {
    const sky: Heavens = {
      of: (key) => (key === "Patch City" ? { planet: "Bloom", kind: "station" } : null),
      systems: ["Stanton", "Pyro"],
      planets: (s) => (s === "Stanton" ? ["Hurston", "Crusader", "ArcCorp", "microTech"] : ["Pyro I", "Bloom"]),
      hue: () => "",
    };
    const t = buildTree([at("Patch City", ["Pyro"]), at("Gateway", ["Pyro"]), NB, LORVILLE].map((p) => thing(p)), []);
    expect(bySystem(placesOf(t, sky).spots, sky).map((s) => [s.name, s.columns.map((c) => c.name)])).toEqual([
      ["Stanton", ["Hurston", "microTech"]],
      ["Pyro", ["Bloom", ""]],
    ]);
  });

  it("finds a place by its name, its planet or its system", () => {
    const { spots } = placesOf(buildTree([at("HUR-L1 Green Glade Station", ["Hurston", "Stanton"]), LORVILLE, NB].map((p) => thing(p)), []));
    const find = (q: string) => findSpots(spots, q).map((s) => s.name).sort();
    expect(find("glade")).toEqual(["HUR-L1"]);
    expect(find("hurston")).toEqual(["HUR-L1", "Lorville"]);
    expect(find("stanton lor")).toEqual(["Lorville"]);
    expect(find("")).toHaveLength(3);
  });
});

// ── Rows ────────────────────────────────────────────────────────────────────

describe("rows", () => {
  const crafted = { ingredients: [], properties: [] };
  const pistol = (name: string, o: Partial<OwnedItemView> = {}) => item(kind(name, "WeaponPersonal", "Small"), o);
  const piece = (set: string, t: string, p = NB, of = storage) => item(kind(`${set} ${t}`, `Char_Armor_${t === "Core" ? "Torso" : t}`, "Heavy"), { place: of(p) });
  const rows = (items: OwnedItemView[], ships: ShipView[] = [], show: "" | "ships" | "bricked" = "") => {
    const t = buildTree(items, ships);
    return rowsOf(ownedItems(t, show), placesOf(t), show ? undefined : fittedBy(t));
  };

  it("reads the model and the variant from a name", () => {
    expect(modelOf('Arclight "Executive Edition" Pistol')).toEqual({ model: "Arclight Pistol", variant: "Executive Edition" });
    expect(modelOf("LH86 Pistol")).toEqual({ model: "LH86 Pistol", variant: "" });
  });

  it("has one row for a weapon with its versions, and one of its own for what you made", () => {
    const list = rows([pistol('Arclight "Glimmer" Pistol'), pistol("Arclight Pistol", { stack: 2 }), pistol('Arclight "Executive Edition" Pistol'), pistol("Arclight Pistol", { crafted }), pistol("LH86 Pistol")]);
    const [group, rest] = groupRows(list, "Weapons", "kind", ["Pistols"], ["Weapons"]);
    expect([group.label, group.rows.map((r) => r.title)]).toEqual(["Crafted and kitted", ["Arclight Pistol"]]);
    expect(rest.rows.map((r) => [r.title, r.n, r.versions.map((v) => `${v.name}${v.n}`)])).toEqual([
      ["Arclight Pistol", 4, ["Executive Edition1", "Glimmer1", "2"]],
      ["LH86 Pistol", 1, ["1"]],
    ]);
  });

  it("calls a set full only where all of it lies, storage and hangar together", () => {
    const four = ["Helmet", "Core", "Arms", "Legs"];
    const split = four.map((t, i) => piece("Antium", t, i < 2 ? NB : LORVILLE));
    const near = four.map((t, i) => piece("Monde", t, NB, i < 2 ? storage : hangar));
    const list = rows([...split, ...near]);
    expect(list.map((r) => [r.title, r.n, r.full])).toEqual([
      ["Antium", 4, false],
      ["Monde", 4, true],
    ]);
    expect(list.filter(isGear).map((r) => r.title)).toEqual(["Monde"]);
  });

  it("shows attachments with their weapon, never as rows", () => {
    const rifle = item(kind("P6-LR Sniper Rifle", "WeaponPersonal", "Medium"));
    const scope = item(kind("Myers (4x Telescopic)", "WeaponAttachment", "IronSight"), { holders: [holder(rifle)] });
    const list = rows([rifle, scope]);
    expect(list.map((r) => [r.title, r.what])).toEqual([["P6-LR Sniper Rifle", "kitted"]]);
  });

  it("counts a part on a ship beside the loose ones, and lists it when asked", () => {
    const s = ship("Golem");
    const shield = kind("AllStop", "Shield");
    const items = [item(shield), item(shield, { place: hangar(), holders: [holder(s)], fitted: true })];
    const [r] = rows(items, [s]);
    expect([r.n, r.ships.map((x) => [x.ship.name, x.n])]).toEqual([1, [["Golem", 1]]]);
    expect(rows(items, [s], "ships")[0].n).toBe(2);
  });

  it("leaves bricked ones out until asked for", () => {
    const items = [pistol("LH86 Pistol", { ownership: "bricked" })];
    expect(rows(items)).toEqual([]);
    expect(rows(items, [], "bricked")).toHaveLength(1);
  });

  it("says where in two words", () => {
    const text = (items: OwnedItemView[]) => {
      const t = buildTree(items, []);
      return standText(standsOf(t.items, placesOf(t)));
    };
    const g = (o: Partial<OwnedItemView> = {}) => pistol("LH86 Pistol", o);
    expect(text([g()])).toEqual({ place: "New Babbage", under: "Storage" });
    expect(text([g(), g({ place: hangar() })])).toEqual({ place: "New Babbage", under: "Storage and hangar" });
    expect(text([g({ stack: 3 }), g({ place: storage(LORVILLE) })])).toEqual({ place: "2 places", under: "most at New Babbage" });
    expect(text([g({ place: ON_YOU })])).toEqual({ place: "On you", under: "Worn" });
  });

  it("is found by what it is, what is on it and where it is", () => {
    const rifle = item(kind("P6-LR Sniper Rifle", "WeaponPersonal", "Medium"), { place: storage(LORVILLE) });
    const scope = item(kind("Myers", "WeaponAttachment", "IronSight"), { holders: [holder(rifle)] });
    const t = buildTree([rifle, scope], []);
    const text = searchText(t.items[0], placesOf(t));
    for (const word of ["snipers", "myers", "hurston", "storage"]) expect(text).toContain(word);
  });
});

// ── Ships ───────────────────────────────────────────────────────────────────

describe("ships", () => {
  it("has one row for ships nobody can tell apart, and one each where they stand somewhere", () => {
    const k = kind("Golem", "NOITEM_Vehicle");
    const lost = (key: string, o: Partial<ShipView> = {}) => ship("Golem", { key, kind: k, place: null, ...o });
    const t = buildTree([], [lost("1"), lost("2"), lost("3", { source: "rental" }), lost("4", { geid: null }), ship("Golem", { key: "5", kind: k }), ship("Golem", { key: "6", kind: k })]);
    const list = shipsOf(t, placesOf(t), []);
    expect(list.map((s) => [s.nodes.length, s.spot?.name])).toEqual([
      [2, "Place not readable"],
      [1, "Place not readable"],
      [1, "Not spawned yet"],
      [1, "New Babbage"],
      [1, "New Babbage"],
    ]);
  });

  it("says which ship one stands in", () => {
    const carrier = ship("Carrack");
    const rover = ship("Rover", { holders: [holder(carrier)] });
    const t = buildTree([], [carrier, rover]);
    const [a, b] = shipsOf(t, placesOf(t), []);
    expect([a.aboard.map((n) => n.name), b.on?.name, b.spot?.name]).toEqual([["Rover"], "Carrack", "New Babbage"]);
  });
});
