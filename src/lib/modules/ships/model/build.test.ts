import { describe, expect, it } from "vitest";
import type { PartView, SlotView, StatView } from "$lib/bindings";
import { changesBetween } from "./changes";
import { rateParts } from "./partRating";

const slot = (path: string, item: string | null, children: SlotView[] = []) => ({ path: path.split("/"), item, name: item, crafted: null, stats: [], children }) as unknown as SlotView;
const stats = (o: Record<string, number>) => Object.entries(o).map(([key, value]) => ({ key, value }) as StatView);

describe("changes", () => {
  const before = [slot("a", "x"), slot("b", "x"), slot("t", "turret", [slot("t/1", "x")]), slot("e", null)];
  it("has none for the same parts", () => {
    expect(changesBetween(before, before)).toEqual([]);
  });
  it("counts alike swaps as one, and a part in an empty port", () => {
    const now = [slot("a", "y"), slot("b", "y"), slot("t", "turret", [slot("t/1", "x")]), slot("e", "z")];
    const c = changesBetween(now, before);
    expect(c.map((x) => [x.paths.length, x.was?.item ?? null, x.now.item])).toEqual([
      [2, "x", "y"],
      [1, null, "z"],
    ]);
  });
  it("names a swapped mount, not what hangs in it, and an emptied port", () => {
    expect(changesBetween([slot("t", "other", [slot("t/1", "y")])], before).map((x) => x.now.item)).toEqual(["other"]);
    expect(changesBetween([slot("a", null)], before)[0]).toMatchObject({ now: { item: null }, was: { item: "x" } });
  });
});

describe("a part's ratings", () => {
  const guns = [1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({ item: `g${n}`, itemType: "WeaponGun", size: 3, stats: stats({ dmgEnergy: 100 * 2 ** (n - 5), dps: 500 }) }) as PartView);
  const rate = rateParts(guns);
  it("stand among its own size", () => {
    expect(rate("WeaponGun", 3, guns[4].stats).map((r) => r.points)).toEqual([5, 5]);
    expect(rate("WeaponGun", 3, guns[6].stats)[0].points).toBe(7);
    expect(rate("WeaponGun", 4, guns[6].stats)[0].points).toBeNull();
  });
  it("are dashes for a distortion gun, and none for what is not rated", () => {
    expect(rate("WeaponGun", 3, stats({ dmgDistortion: 900, dps: 900 })).map((r) => r.points)).toEqual([null, null]);
    expect(rate("FuelTank", 1, [])).toEqual([]);
  });
});
