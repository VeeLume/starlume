import { describe, expect, it } from "vitest";
import type { CatalogItemView } from "$lib/bindings";
import { UNKNOWN, boxName, fmtChance, fmtChances, fmtCraft, found, hasSource, shelve, spotNames, wordsOf } from "./model";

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
  shops: [],
  market: null,
  craft: null,
  loot: [],
  ships: 0,
  ...over,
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
  it("does not take an armour's reduction for a colour", () => {
    const [core] = shelve([item({ name: "ADP Core Blue", stat: "Heavy", note: "40% reduction" })]);
    expect(found(core, wordsOf("heavy core"))).toBe(true);
    expect(found(core, wordsOf("red"))).toBe(false);
  });
  it("matches a size as a whole", () => {
    expect(found(s10, wordsOf("s1"))).toBe(false);
    expect(found(s10, wordsOf("s10 missile"))).toBe(true);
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
});

it("names a loot container, and one without a name", () => {
  expect(boxName({ name: "Weapon case", body: false })).toBe("Weapon case");
  expect(boxName({ name: null, body: false })).toBe("Container");
  expect(boxName({ name: null, body: true })).toBe("On a body");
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
