import { describe, expect, it } from "vitest";
import type { CandidateView } from "$lib/bindings";
import { facetsOf, figuresOf, firstOrder, ordersOf, shipFigures, sorted, sourceOf } from "./offer";

const gun = (name: string, dps: number | null, more: Partial<CandidateView> = {}) =>
  ({ item: name, name, size: 3, grade: 1, class: null, itemType: "WeaponGun", stats: [{ key: "alpha", value: 100 }, { key: "dmgEnergy", value: 100 }], impact: { gunDps: dps }, owned: [], shops: [], market: [], ...more }) as unknown as CandidateView;
const sells = (price: number) => [{ terminal: "Shop", place: "Orison · Crusader · Stanton", price, updated: 0 }];

describe("parts that fit", () => {
  const list = [gun("A Repeater", 10), gun("B Cannon", 30, { shops: sells(5000) }), gun("C Cannon", null, { shops: sells(900) })];
  const ships = shipFigures("WeaponGun", { tour: null, coolantAsked: null });
  const orders = ordersOf(list, figuresOf(list), ships);
  it("start with what does most for the ship, the unknown last either way", () => {
    const first = firstOrder("WeaponGun", orders);
    expect(first.key).toBe("ship:gunDps");
    expect(sorted(list, first, true).map((c) => c.name[0])).toEqual(["B", "A", "C"]);
    expect(sorted(list, first, false).map((c) => c.name[0])).toEqual(["A", "B", "C"]);
  });
  it("go cheapest first by price", () => {
    const price = orders.find((o) => o.key === "price");
    expect(sorted(list, price, true).map((c) => c.name[0])).toEqual(["C", "B", "A"]);
  });
  it("are narrowed only by what tells them apart", () => {
    expect(facetsOf(list).map((f) => [f.id, f.values])).toEqual([["kind", ["Cannon", "Repeater"]]]);
  });
  it("say the nearest way to get one: held, sold, from players, none", () => {
    expect(sourceOf(gun("x", 1, { owned: [{ place: "Levski", count: 2 }], shops: sells(5) } as never))).toMatchObject({ value: "You hold 2", from: "Levski" });
    expect(sourceOf(list[1])).toMatchObject({ value: "5,000", from: "in Orison" });
    expect(sourceOf(gun("x", 1, { market: [{ side: "sell", tier: 0, listings: 1, now: 7000, week: 0, month: 0 }] } as never))).toMatchObject({ value: "7,000", from: "from players" });
    expect(sourceOf(list[0]).none).toBe(true);
  });
});
