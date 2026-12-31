import { describe, expect, it } from "vitest";
import type { BlueprintRowView, MissionEntryView, StockStackView } from "$lib/bindings";
import { colourGrid, groupItems, itemsOf, partText, partsOf, place, recipesOf, sayOf, setNameOf, shelfOf, sortItems, waysOf, type Mine } from "./browse";
import { stockIndex } from "./model";

let next = 1;
const row = (over: Partial<BlueprintRowView>): BlueprintRowView => ({
  guid: `g${next++}`,
  name: over.familyName ?? "X",
  family: over.familyName ?? "f",
  familyName: "X",
  variant: null,
  category: null,
  itemType: "Char_Armor_Torso",
  subType: "Heavy",
  size: 1,
  grade: 1,
  class: null,
  manufacturer: null,
  craftSeconds: 270,
  materials: [{ name: "Tungsten", scu: 0.1, count: null, minQuality: 0 }],
  ...over,
});
/** One piece in its colours; a guid is the blueprint's name. */
const piece = (set: string, name: string, itemType: string, colours: (string | null)[], over: Partial<BlueprintRowView> = {}) =>
  colours.map((variant) => {
    const full = `${set} ${name}${variant ? ` ${variant}` : ""}`;
    return row({ familyName: `${set} ${name}`, name: full, guid: full, variant, itemType, ...over });
  });
const nothing: Mine = { owns: () => false, stock: new Map(), ways: new Map(), markOf: () => null };
const stack = (name: string, quality: number, amount: number): StockStackView => ({ name, quality, amount, bulk: true, place: "Area18" });

describe("the shelves", () => {
  const at = (itemType: string, subType = "UNDEFINED", size = 1, name = "") => shelfOf({ itemType, subType, size, name });

  it("files each blueprint under a kind and a part", () => {
    expect(at("Cooler", "UNDEFINED", 0)).toEqual({ kind: "Coolers", part: "Size 0", piece: "" });
    expect(at("Char_Armor_Helmet", "Heavy")).toEqual({ kind: "Armour", part: "Heavy", piece: "Helmet" });
    expect(at("Char_Armor_Backpack", "LightArmor").part).toBe("Light");
    expect(at("Char_Armor_Helmet", "Helmet").part).toBe("Flight and other");
    expect(at("Gadget").part).toBe("Gadgets");
    expect(at("WeaponPersonal", "Gadget", 1, "MaxLift Tractor Beam")).toMatchObject({ kind: "Mining and salvage", part: "Tractor beams" });
    expect(at("")).toMatchObject({ kind: "Other", part: "Everything else" });
  });

  it("files weapons by class", () => {
    const weapon = (sub: string, name: string) => at("WeaponPersonal", sub, 1, name).part;
    expect([weapon("Small", "S38 Pistol"), weapon("Medium", "A03 Sniper Rifle"), weapon("Medium", "C54 SMG"), weapon("Medium", "P4-AR Rifle")]).toEqual([
      "Pistols",
      "Snipers",
      "SMGs",
      "Rifles",
    ]);
  });
});

describe("the items", () => {
  it("names a set by its pieces' names", () => {
    expect(setNameOf("Antium Core")).toBe("Antium");
    expect(setNameOf("ORC-mkV Legs")).toBe("ORC-mkV");
    expect(setNameOf("Tailwind Flight Suit")).toBe("Tailwind Flight Suit");
  });

  const armour = [
    ...piece("Antium", "Core", "Char_Armor_Torso", [null, "Jet"]),
    ...piece("Antium", "Helmet", "Char_Armor_Helmet", ["Sand", null, "Jet"], { subType: "Helmet" }),
    ...piece("Monde", "Arms", "Char_Armor_Arms", [null], { subType: "Medium" }),
  ];

  it("makes a set one item, with the weight of its body", () => {
    const [antium, monde] = itemsOf(armour);
    expect(antium).toMatchObject({ key: "set:Antium", title: "Antium", part: "Heavy", blueprints: 5, colours: 3 });
    expect(antium.pieces.map((p) => p.name)).toEqual(["Helmet", "Core"]);
    expect([partText(antium), partText(monde)]).toEqual(["Heavy armour", "Medium armour"]);
  });

  it("lays colours against pieces, Base first, gaps empty", () => {
    const [antium] = itemsOf(armour);
    expect(colourGrid(antium).map((r) => [r.name, r.cells.map((c) => c?.name ?? null)])).toEqual([
      ["Base", ["Antium Helmet", "Antium Core"]],
      ["Jet", ["Antium Helmet Jet", "Antium Core Jet"]],
      ["Sand", ["Antium Helmet Sand", null]],
    ]);
  });

  it("reads a colour that is only in the family's name", () => {
    const rows = ["Red", "Blue"].map((c) => row({ familyName: `Pro Helmet ${c}`, itemType: "Char_Armor_Helmet" }));
    const [pro, ...rest] = itemsOf(rows);
    expect([pro.title, pro.colours, rest.length]).toEqual(["Pro", 2, 0]);
  });

  it("folds an item's variants, and leaves out what the game never names", () => {
    const gun = (variant: string | null) => row({ familyName: "P4-AR Rifle", variant, itemType: "WeaponPersonal", subType: "Medium" });
    const items = itemsOf([gun("Snow"), gun(null), row({ familyName: "BP_CRAFT_COOL_S04", itemType: "Cooler" })]);
    expect(items.map((i) => [i.title, i.families[0].variants.map((v) => v.variant)])).toEqual([["P4-AR Rifle", [null, "Snow"]]]);
  });

  it("gives Ctrl+K what a link opens", () => {
    const cooler = row({ familyName: "Bracer", itemType: "Cooler", size: 1 });
    expect(recipesOf([...armour, cooler]).map((r) => [r.key, r.kind])).toEqual([
      ["set:Antium", "Armour set"],
      ["set:Monde", "Armour set"],
      ["Bracer", "Coolers"],
    ]);
  });
});

describe("how close you are", () => {
  const material = (name: string) => ({ name, scu: 1, count: null, minQuality: 0 });
  const gun = (name: string, materials: string[] = ["Iron"], craftSeconds = 60) =>
    row({ guid: name, familyName: name, itemType: "WeaponPersonal", subType: "Medium", materials: materials.map(material), craftSeconds });
  const way = (standing: "open" | "higher" | "after" | "done" | null, chance = 0.125) => ({ mission: "m", title: "Job", faction: "F", standing, note: "From Contractor", chance });
  const see = (r: BlueprintRowView, mine: Partial<Mine>) => {
    const p = place(itemsOf([r])[0], { ...nothing, ...mine });
    return [p.stage, sayOf(p).say, sayOf(p).under];
  };
  const mine = { owns: () => true, stock: stockIndex([stack("Iron", 500, 2), stack("Gold", 500, 0.1)]) };

  it("counts the materials that are missing once the blueprint is yours", () => {
    expect(see(gun("A"), mine)).toEqual(["ready", "Ready", "to craft"]);
    expect(see(gun("A", ["Iron", "Gold"]), mine)).toEqual(["one", "Needs Gold", "not enough in stock"]);
    expect(see(gun("A", ["Tin", "Zinc"]), mine)).toEqual(["two", "Needs Tin, Zinc", "not in stock"]);
    expect(see(gun("A", ["Tin", "Zinc", "Lead"]), mine)).toEqual(["more", "Needs 3 materials", "not in stock"]);
    expect(see(gun("A"), { ...mine, stock: null })).toEqual(["yours", "Iron", "your stock is not read"]);
    expect(see(gun("A", []), mine)[0]).toBe("yours");
  });

  it("names the nearest way to a blueprint you lack", () => {
    const by = (...ways: ReturnType<typeof way>[]) => ({ ways: new Map([["A", ways]]) });
    expect(see(gun("A"), by(way("higher"), way("open")))).toEqual(["open", "Mission open", "12.5% a run"]);
    expect(see(gun("A"), by(way("higher")))).toEqual(["rank", "Contractor", "rank needed"]);
    expect(see(gun("A"), by(way("after")))[0]).toBe("after");
    expect(see(gun("A"), by(way("done")))[0]).toBe("shut");
    expect(see(gun("A"), by(way(null)))).toEqual(["mission", "From a mission", "12.5% a run"]);
    expect(see(gun("A"), {})).toEqual(["none", "No mission", "gives the blueprint"]);
    expect(see(gun("A"), { ways: null })[0]).toBe("unknown");
  });

  it("opens a set on the piece that is closest", () => {
    const set = itemsOf([
      ...piece("Antium", "Helmet", "Char_Armor_Helmet", [null], { materials: [material("Tin")] }),
      ...piece("Antium", "Core", "Char_Armor_Torso", [null, "Jet"], { materials: [material("Iron")] }),
    ])[0];
    const placed = place(set, { ...nothing, ...mine, owns: (g) => g !== "Antium Core" });
    expect(placed).toMatchObject({ stage: "ready", owned: 2, ownedPieces: ["Helmet", "Core"] });
    expect(placed.lead.title).toBe("Antium Core");
  });

  it("orders and groups the list", () => {
    const rows = [gun("C SMG", ["Tin"]), gun("B Rifle"), gun("A Rifle", ["Tin"], 30), gun("D Rifle")].map((r) => place(itemsOf([r])[0], { ...nothing, ...mine, owns: (g) => g !== "D Rifle" }));
    const names = (sort: string) => sortItems(rows, sort).map((i) => i.title[0]).join("");
    expect([names("near"), names("time"), names("name")]).toEqual(["BACD", "ABCD", "ABCD"]);
    const near = sortItems(rows, "near");
    expect(groupItems(near, "stage").map((g) => [g.label, g.rows.length])).toEqual([
      ["Ready to craft", 1],
      ["One material short", 2],
      ["No mission gives the blueprint", 1],
    ]);
    expect(partsOf(rows)).toEqual(["SMGs", "Rifles"]);
    expect(groupItems(near, "part").map((g) => [g.label, g.rows.length])).toEqual([
      ["SMGs", 1],
      ["Rifles", 3],
    ]);
  });
});

describe("the missions that give a blueprint", () => {
  const ladder = [
    ["Neutral", 0],
    ["Contractor", 1000],
  ].map(([name, min_reputation], i) => ({ id: `r${i}`, name: name as string, min_reputation: min_reputation as number }));
  const mission = (id: string, title: string, rank: string, chance: number, gives: string[], event = false) =>
    ({
      mission_id: id,
      title,
      debug_name: id,
      contracts: [id],
      faction: { guid: "f", name: "Headhunters" },
      rep_required: [{ faction: "Headhunters", min_rank: rank, max_rank: null, min_rank_index: null, max_rank_index: null, exclude: false, scope: "s", ladder, faction_geid: "100" }],
      chain_gates: [],
      event_rewards: event ? [{}] : [],
      once_only: false,
      blueprint_rewards: [{ pool_name: "p", chance, blueprints: gives.map((g) => ({ blueprint_record_guid: g, name: g, weight: 1 })) }],
    }) as unknown as MissionEntryView;
  const you = { rows: [], completed: new Set<string>(), tags: new Map<string, number>() };

  it("puts those you can take first, one version of each", () => {
    const list = [
      mission("a", "Big job", "Contractor", 1, ["x"]),
      mission("b", "Small job", "Neutral", 0.5, ["x", "y"]),
      mission("c", "Small job", "Neutral", 0.8, ["x", "y"]),
      mission("d", "Party", "Neutral", 1, ["x"], true),
    ];
    const ways = waysOf(list, you, (g) => g === "y").get("x")!;
    expect(ways.map((w) => [w.mission, w.note, w.chance])).toEqual([
      ["c", "You can take it", 0.8],
      ["a", "From Contractor", 1],
      ["d", "Only while an event runs", 1],
    ]);
    expect(waysOf(list, null, () => false).get("y")!.map((w) => [w.standing, w.note, w.chance])).toEqual([[null, "Any rank", 0.4]]);
  });

  it("writes a title the way the game fills it in", () => {
    const [way] = waysOf([mission("a", "[Location] <EM4>Sweep</EM4>", "Neutral", 1, ["x"])], you, () => false).get("x")!;
    expect(way.title).toBe("Place Sweep");
  });
});
