import { describe, expect, it } from "vitest";
import type { CatalogItemView } from "$lib/bindings";
import { UNKNOWN, boxCount, boxName, fmtChance, fmtChances, fmtCraft, found, hasSource, inScope, rowsOf, shelve, shelvesOf, sourcesText, spotCount, spotNames, wordsOf } from "./model";

const item = (over: Partial<CatalogItemView>): CatalogItemView => ({
  guids: [over.name ?? "x"],
  name: "x",
  itemType: "Char_Armor_Torso",
  grade: 0,
  maker: null,
  stat: null,
  note: null,
  family: over.name ?? "x",
  familyName: over.name ?? "x",
  label: null,
  sources: [],
  price: null,
  asked: false,
  ...over,
});
const adp = (label: string | null, over: Partial<CatalogItemView> = {}) =>
  item({ name: label ? `ADP Core ${label}` : "ADP Core", family: "adp", familyName: "ADP Core", label, ...over });
const closed = () => false;
const none = () => 0;

describe("rows", () => {
  const core = [
    adp("Red", { sources: ["market"], price: 100, asked: true }),
    adp(null, { sources: ["loot"] }),
    adp("Blue", { sources: ["shop", "loot"], price: 900 }),
  ];

  it("folds colourways into one row with their sources together", () => {
    const [row, ...rest] = rowsOf(shelve(core), closed, (g) => (g[0] === "ADP Core Red" ? 2 : 1));
    expect(rest).toEqual([]);
    expect(row.kind).toBe("family");
    expect(row.title).toBe("ADP Core");
    expect(row.sources).toEqual(["shop", "market", "loot"]);
    expect(row.held).toBe(4);
  });

  it("prefers a shop's price to a cheaper asking price", () => {
    expect(rowsOf(shelve(core), closed, none)[0].price).toEqual({ amount: 900, asked: false });
  });

  it("lists the members under an open family, the plain one first", () => {
    const rows = rowsOf(shelve(core), (k) => k === "family:adp", none);
    expect(rows.map((r) => r.title)).toEqual(["ADP Core", "Standard", "Blue", "Red"]);
    expect(rows.slice(1).every((r) => r.kind === "member")).toBe(true);
  });

  it("shows a family's last match as the item it is", () => {
    const left = shelve(core).filter((x) => hasSource(x, "shop"));
    const [row] = rowsOf(left, closed, none);
    expect(row.kind).toBe("item");
    expect(row.title).toBe("ADP Core Blue");
  });

  it("orders by shelf, then size, then name", () => {
    const rows = rowsOf(
      shelve([
        item({ name: "Hat", itemType: "Char_Clothing_Hat" }),
        item({ name: "Big", itemType: "Shield", stat: "S10" }),
        item({ name: "Zed", itemType: "Shield", stat: "S2" }),
        item({ name: "Abe", itemType: "Shield", stat: "S2" }),
      ]),
      closed,
      none,
    );
    expect(rows.map((r) => r.title)).toEqual(["Abe", "Zed", "Big", "Hat"]);
  });
});

describe("search", () => {
  const [s1, s10] = shelve([
    item({ name: "FR-66", itemType: "Shield", stat: "S1", note: "Military", grade: 1, maker: "Gorgon Defender Industries" }),
    item({ name: "Calamity", itemType: "Missile", stat: "S10" }),
  ]);

  it("takes type, size, grade, class and maker in any order", () => {
    expect(found(s1, wordsOf("military shield s1 grade A gorgon"))).toBe(true);
    expect(found(s1, wordsOf("grade b shield"))).toBe(false);
  });
  it("matches a size as a whole", () => {
    expect(found(s10, wordsOf("s1"))).toBe(false);
    expect(found(s10, wordsOf("s10 missile"))).toBe(true);
  });
  it("scopes by group and by shelf", () => {
    expect(inScope(s1, { scope: "Ship parts", shelf: "" })).toBe(true);
    expect(inScope(s1, { scope: "Ship parts", shelf: "Coolers" })).toBe(false);
    expect(inScope(s1, { scope: "Armour", shelf: "" })).toBe(false);
  });
});

describe("sources", () => {
  const [known, unknown] = shelve([item({ name: "a", sources: ["loot", "shop"] }), item({ name: "b" })]);

  it("leaves unsourced items out unless they are asked for", () => {
    expect(hasSource(known, "")).toBe(true);
    expect(hasSource(unknown, "")).toBe(false);
    expect(hasSource(unknown, UNKNOWN)).toBe(true);
    expect(hasSource(known, UNKNOWN)).toBe(false);
  });
  it("names them in the row's order", () => {
    expect(sourcesText(known.item.sources)).toBe("Shops, Loot");
    expect(sourcesText([])).toBe("No known source");
  });
});

it("lists each shelf of a scope once", () => {
  const names = shelvesOf("Ship parts").map((s) => s.name);
  expect(new Set(names).size).toBe(names.length);
  expect(names[0]).toBe("Shields");
});

it("words a loot container and where it can be", () => {
  const box = { picture: 0, name: "Weapon case", body: false, low: 0.1, high: 0.1, places: 1, spots: 36, boxes: 2.9 };
  expect([boxName(box), spotCount(box), boxCount(box, 1)]).toEqual(["Weapon case", "36 spots", "about 3 boxes"]);
  expect(boxCount({ ...box, places: 6 }, 8)).toBe("under 1 box each");
  const always = { ...box, places: 2, boxes: 36 };
  expect([spotCount(always), boxCount(always, 1), boxCount(always, 2)]).toEqual(["36 boxes", "36 boxes", "about 18 boxes each"]);
  expect(boxName({ ...box, name: null })).toBe("Container");
  const body = { ...box, picture: null, name: null, body: true, spots: 1, boxes: 1 };
  expect([boxName(body), spotCount(body)]).toEqual(["On a body", "1 body"]);
});

it("names the places of a loot site", () => {
  expect(spotNames(["IX", "X"], 0)).toBe("IX, X");
  expect(spotNames(["BRK-127"], 31)).toBe("BRK-127, and 31 without a number");
  expect(spotNames([], 1)).toBe("1 place");
});

it("writes chances and craft times", () => {
  expect(fmtChance(0.019)).toBe("1.9%");
  expect(fmtChance(0.0001)).toBe("<0.1%");
  expect(fmtChance(0.14)).toBe("14%");
  expect(fmtChances(0.0001, 0.14)).toBe("<0.1 to 14%");
  expect(fmtChances(0.1401, 0.1399)).toBe("14%");
  expect([45, 90, 720, 5400, 7200].map(fmtCraft)).toEqual(["45 s", "1 min 30 s", "12 min", "1 h 30 min", "2 h"]);
});
