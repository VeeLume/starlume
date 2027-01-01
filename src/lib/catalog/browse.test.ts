import { describe, expect, it } from "vitest";
import type { CatalogItemView, CatalogPlaceView } from "$lib/bindings";
import {
  atPlace,
  bestAt,
  countPlaces,
  easiest,
  entriesOf,
  factsOf,
  figuresOf,
  groupHits,
  isAt,
  matching,
  narrow,
  partsOf,
  placeGroups,
  placeName,
  placeText,
  placesOf,
  rowsOf,
  splitArmour,
  waysOf,
  type Around,
} from "./browse";
import { hasSource, shelve, wordsOf } from "./model";

const item = (name: string, over: Partial<CatalogItemView> = {}): CatalogItemView => ({
  guids: [name],
  name,
  itemType: "Shield",
  grade: 0,
  maker: null,
  stat: null,
  note: null,
  family: name,
  familyName: name,
  label: null,
  sources: [],
  shops: [],
  market: null,
  craft: null,
  loot: [],
  ships: 0,
  ...over,
});
const torso = (name: string, over: Partial<CatalogItemView> = {}) => item(name, { itemType: "Char_Armor_Torso", stat: "Heavy", ...over });
const helmet = (name: string, over: Partial<CatalogItemView> = {}) => item(name, { itemType: "Char_Armor_Helmet", stat: "Heavy", ...over });
const place = (source: "shop" | "loot", name: string, system: string, body = "", places = 1): CatalogPlaceView => ({ source, name, system, body, places });

const places = placesOf([
  place("loot", "Farro Data Center", "Pyro", "Pyro IV", 10),
  place("shop", "Area 18", "Stanton", "ArcCorp"),
  place("shop", "Green Imperial Housing Exchange", "Stanton", "Yela"),
  place("shop", "Ruin Station", "Pyro", "Terminus"),
]);
const [farro, area, grim] = places;
const around: Around = { places, boxes: [{ name: "Weapon case", body: false }], owns: (b) => b === "mine", read: true };
const hits = (...items: CatalogItemView[]) => matching(entriesOf(shelve(items)), []);
const members = (...items: CatalogItemView[]) => entriesOf(shelve(items))[0].members;

describe("entries", () => {
  it("reads an armour piece's set and colour from its name", () => {
    expect(splitArmour("Arden-SL Core Red Alert")).toEqual({ set: "Arden-SL", colour: "Red Alert" });
    expect(splitArmour("ADP-mk4 Arms (Modified)")).toEqual({ set: "ADP-mk4", colour: "Modified" });
    expect(splitArmour("Pembroke Armor")).toEqual({ set: "Pembroke", colour: "" });
    expect(splitArmour("Ace Interceptor Racing Flight Suit")).toEqual({ set: "Ace Interceptor Racing Flight Suit", colour: "" });
  });

  it("makes an armour one entry, its pieces from head to foot", () => {
    const [set, ...rest] = entriesOf(shelve([torso("ADP Core Red"), torso("ADP Core"), helmet("ADP Helmet", { stat: "Light" })]));
    expect(rest).toEqual([]);
    expect([set.title, set.kind, set.part, set.set]).toEqual(["ADP", "Armour", "Heavy", true]);
    expect(set.members.map((m) => [m.piece, m.label])).toEqual([
      ["Helmet", ""],
      ["Core", ""],
      ["Core", "Red"],
    ]);
  });

  it("folds the versions of anything else by its family", () => {
    const like = { itemType: "WeaponPersonal", stat: "Assault Rifle", family: "p4", familyName: "P4-AR" };
    const [gun] = entriesOf(shelve([item("P4-AR Rifle Red", { ...like, label: "Red" }), item("P4-AR Rifle", like)]));
    expect([gun.title, gun.kind, gun.part]).toEqual(["P4-AR", "Weapons", "Rifles"]);
    expect(gun.members.map((m) => m.label)).toEqual(["", "Red"]);
  });

  it("puts parts in the order they are told", () => {
    const sizes = entriesOf(shelve(["S10", "S2", "S0"].map((stat) => item(stat, { stat }))));
    expect(partsOf(sizes)).toEqual(["Size 0", "Size 2", "Size 10"]);
    expect(partsOf(entriesOf(shelve([item("m", { itemType: "Turret", stat: "S1" }), item("b", { itemType: "Missile", stat: "S1" })])))).toEqual(["Missiles", "Mounts"]);
  });
});

describe("filters", () => {
  const list = [
    torso("ADP Core", { sources: ["shop"], shops: [[area.index, 100]] }),
    torso("ADP Core Red", { sources: ["loot"], loot: [[farro.index, 0.02, 0]] }),
    item("Bulwark", { sources: ["shop"], shops: [[grim.index, 50], [area.index, 60]] }),
  ];

  it("keep the members that pass, and no entry without one", () => {
    expect(matching(entriesOf(shelve(list)), wordsOf("red")).map((h) => [h.entry.title, h.members.length])).toEqual([["ADP", 1]]);
    expect(narrow(hits(...list), (m) => hasSource(m, "shop")).map((h) => h.members.map((m) => m.item.name))).toEqual([["ADP Core"], ["Bulwark"]]);
    expect(narrow(hits(...list), (m) => isAt(m, grim)).map((h) => h.entry.title)).toEqual(["Bulwark"]);
  });

  it("count an entry once a place", () => {
    const counts = countPlaces(hits(...list, torso("ADP Core Blue", { shops: [[area.index, 1]] })));
    expect(counts.get(area.index)).toBe(2);
    expect(placeGroups(places, "shop", counts)).toEqual([
      { system: "Stanton", places: [{ place: area, n: 2 }, { place: grim, n: 1 }] },
    ]);
    expect(placeGroups(places, "loot", counts).map((g) => g.system)).toEqual(["Pyro"]);
  });

  it("name a place as players do", () => {
    expect(placeName("Green Imperial Housing Exchange")).toBe("GrimHEX");
    expect(placeName("HUR-L1 Green Glade Station")).toBe("HUR-L1");
    expect(placeName("Area 18")).toBe("Area 18");
    expect(placeText(farro)).toEqual(["10 places", "Pyro IV"]);
    expect(placeText(area)).toEqual(["ArcCorp"]);
    expect(placeText(place("shop", "Pyro Gateway (Nyx)", "Nyx"))).toEqual(["Jump point"]);
    expect(placeText(place("shop", "Levski", "Nyx"))).toEqual(["Nyx"]);
  });
});

describe("the easiest way", () => {
  const sold = item("a", { sources: ["shop", "craft"], shops: [[grim.index, 24750], [area.index, 30497]], craft: { blueprint: "other", seconds: 660 } });

  it("is a shop, then what you can craft, then the rest", () => {
    const all = item("a", { sources: ["shop", "market", "craft", "reward", "loot", "ship"], craft: { blueprint: "mine", seconds: 60 } });
    expect(waysOf(all, around.owns)).toEqual(["shop", "craft", "market", "loot", "ship", "reward"]);
    // A blueprint you have yet to get comes last.
    expect(waysOf(all, () => false).at(-1)).toBe("craft");
  });

  it("says the price and where", () => {
    expect(easiest(members(sold), around)).toEqual({ source: "shop", from: false, figure: "24,750", unit: "aUEC", under: "GrimHEX and 1 more" });
    const cheaper = torso("ADP Core", { sources: ["shop"], shops: [[area.index, 10]] });
    const dearer = torso("ADP Core Red", { sources: ["shop"], shops: [[area.index, 20]] });
    expect(easiest(members(dearer, cheaper), around)).toEqual({ source: "shop", from: true, figure: "10", unit: "aUEC", under: "Area 18" });
  });

  it("knows a blueprint is missing only once yours were read", () => {
    const craft = item("a", { sources: ["craft"], craft: { blueprint: "other", seconds: 660 } });
    expect(easiest(members(craft), around)).toEqual({ source: "craft", from: false, unit: "", figure: "Needs its blueprint", under: "11 min to craft" });
    expect(easiest(members(craft), { ...around, read: false })?.figure).toBe("Can be crafted");
    expect(easiest(members({ ...craft, craft: { blueprint: "mine", seconds: null } }), around)).toEqual({ source: "craft", from: false, unit: "", figure: "You can craft it", under: "" });
  });

  it("has words for players, loot, ships and rewards", () => {
    const one = (over: Partial<CatalogItemView>) => easiest(members(item("a", over)), around);
    expect(one({ sources: ["market"], market: { price: 550000, listings: 1 } })).toEqual({ source: "market", from: false, figure: "~550,000", unit: "aUEC", under: "1 player offers it" });
    expect(one({ sources: ["market"], market: { price: 5, listings: 0 } })?.under).toBe("No offer right now");
    expect(one({ sources: ["loot"], loot: [[farro.index, 0.06, 0]] })).toEqual({ source: "loot", from: false, figure: "6%", unit: "a box", under: "Farro Data Center" });
    expect(one({ sources: ["ship"], ships: 1 })?.figure).toBe("1 mission ship");
    expect(one({ sources: ["reward"] })?.figure).toBe("Mission reward");
    expect(one({})).toBeNull();
  });

  it("says what a picked place asks, and where it is cheaper", () => {
    expect(atPlace(members(sold), area, around)).toEqual({ source: "shop", from: false, figure: "30,497", unit: "aUEC", under: "24,750 in GrimHEX" });
    expect(atPlace(members(sold), grim, around)?.under).toBe("Nowhere cheaper");
    expect(atPlace(members(item("b", { shops: [[area.index, 5]] })), area, around)?.under).toBe("Only here");
    expect(atPlace(members(sold), places[3], around)).toBeNull();
    const red = torso("ADP Core Red", { loot: [[farro.index, 0.02, 0]] });
    const blue = torso("ADP Core Blue", { loot: [[farro.index, 0.04, null]] });
    expect(atPlace(members(red, blue), farro, around)).toEqual({ source: "loot", from: false, figure: "4%", unit: "a box", under: "Container" });
    expect(bestAt(members(red, blue), farro).map((m) => m.label)).toEqual(["Blue", "Red"]);
  });
});

describe("the list", () => {
  const cheap = item("Zed", { stat: "S1", sources: ["shop"], shops: [[grim.index, 5], [area.index, 90]] });
  const dear = item("Abe", { stat: "S2", sources: ["shop"], shops: [[area.index, 50]] });
  const free = item("Mid", { stat: "S1" });
  const labels = (sort: string, heading: "" | "kind" | "part" = "part", at = null as null | typeof area) =>
    groupHits(hits(cheap, dear, free, item("Nil", { stat: "S1" })), sort, heading, at).map((g) => [g.label, ...g.hits.map((h) => h.entry.title)]);

  it("stands under its parts, or by price or name", () => {
    expect(labels("kind")).toEqual([
      ["Size 1", "Mid", "Nil", "Zed"],
      ["Size 2", "Abe"],
    ]);
    expect(labels("price")).toEqual([["", "Zed", "Abe", "Mid", "Nil"]]);
    expect(labels("name")).toEqual([["", "Abe", "Mid", "Nil", "Zed"]]);
  });
  it("goes by the picked shop's prices", () => {
    expect(labels("price", "", area)[0].slice(1, 3)).toEqual(["Abe", "Zed"]);
  });
  it("names an armour's weight in full", () => {
    expect(groupHits(hits(torso("ADP Core")), "kind", "part", null)[0].label).toBe("Heavy armour");
  });

  const set = [torso("ADP Core"), torso("ADP Core Red"), helmet("ADP Helmet Red")];
  it("opens an entry on its colours, the plain one first", () => {
    const [closed, ...none] = rowsOf(hits(...set), () => false);
    expect(none).toEqual([]);
    expect([closed.title, closed.more, closed.open]).toEqual(["ADP", 2, false]);
    const rows = rowsOf(hits(...set), (k) => k === "set:ADP");
    expect(rows.map((r) => [r.title, r.sub, r.members.length])).toEqual([
      ["ADP", false, 3],
      ["Base", true, 1],
      ["Red", true, 2],
    ]);
    expect(rows.map((r) => factsOf(r, "part"))).toEqual([["Helmet", "Core"], ["Core"], ["Helmet", "Core"]]);
  });
  it("names the last version left in full", () => {
    const like = { family: "f", familyName: "ADP Hat", itemType: "Char_Clothing_Hat" };
    const both = entriesOf(shelve([item("ADP Hat Red", { ...like, label: "Red" }), item("ADP Hat", like)]));
    expect(rowsOf(matching(both, wordsOf("red")), () => true).map((r) => r.title)).toEqual(["ADP Hat Red"]);
  });

  it("says of an item what its heading does not", () => {
    const facts = (x: CatalogItemView, heading: "" | "kind" | "part") => factsOf({ ...rowsOf(hits(x), () => false)[0] }, heading);
    const shield = item("Bulwark", { stat: "S1", grade: 3, note: "Industrial", maker: "Basilisk" });
    expect(facts(shield, "")).toEqual(["Shield", "Size 1", "Grade C", "Industrial", "Basilisk"]);
    expect(facts(shield, "kind")).toEqual(["Size 1", "Grade C", "Industrial", "Basilisk"]);
    expect(facts(shield, "part")).toEqual(["Grade C", "Industrial", "Basilisk"]);
    expect(facts(item("P4", { itemType: "WeaponPersonal", stat: "Assault Rifle", maker: "Unknown" }), "part")).toEqual(["Assault Rifle"]);
    expect(facts(item("Hat", { itemType: "Char_Clothing_Legs", stat: "1K µSCU", note: "storage" }), "kind")).toEqual(["Trousers", "1K µSCU storage"]);
    expect(facts(item("Rack", { itemType: "MissileLauncher", stat: "S3" }), "part")).toEqual(["Size 3"]);
  });
});

it("starts an item with the short ones of its facts, and keeps the rest", () => {
  const facts = [
    ["Type", "Assault Rifle"],
    ["Magazine", "40"],
    ["Rate of fire", "650 rpm"],
    ["Attachments", "Optics (S2), Barrel (S2), Underbarrel (S3)"],
    ["Maker", "Behring"],
  ].map(([label, value]) => ({ label, value }));
  const { figures, rest } = figuresOf(facts);
  expect([figures, rest].map((l) => l.map((f) => f.label))).toEqual([["Type", "Magazine", "Rate of fire"], ["Attachments"]]);
});
