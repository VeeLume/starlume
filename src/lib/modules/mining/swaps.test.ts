import { describe, expect, it } from "vitest";
import type { LaserInputView, MiningCatalogView } from "$lib/bindings";
import { bestSwaps, changedSlots, plain, swapsOf, tryWords, withSpares, type Figures, type Swap } from "./swaps";

const none = { resistance: null, instability: null, windowSize: null, windowRate: null, shatterDamage: null, clusterFactor: null, catastrophicRate: null };
const laser = (id: string, size: number, moduleSlots: number) => ({ id, name: `${id} Mining Laser`, size, moduleSlots });
const module = (id: string, modifiers: object, active = false) => ({ id, name: `${id} Module`, modifiers: { ...none, ...modifiers }, powerMultiplier: 1, active });
const catalog = {
  lasers: [laser("arbor", 2, 1), laser("hof", 2, 2), laser("small", 1, 1)],
  modules: [module("focus", { windowSize: 30 }), module("surge", { resistance: -10 }, true), module("filter", {})],
} as unknown as MiningCatalogView;
const head = (id: string, modules: string[] = [], over: Partial<LaserInputView> = {}): LaserInputView => ({
  laser: id,
  modules,
  owner: 0,
  who: null,
  crew: null,
  distanceM: null,
  off: false,
  ...over,
});
const asked = (lasers: LaserInputView[]) => swapsOf(catalog, lasers).map((s) => `${s.target} ${s.id}`);

describe("the swaps worth measuring", () => {
  it("are lasers of the same size and modules that change cracking, an empty slot too", () => {
    expect(asked([head("hof", ["focus"])])).toEqual(["L0 arbor", "S0:0 surge", "S0:1 focus", "S0:1 surge"]);
  });

  it("ask equal heads and equal modules once", () => {
    expect(asked([head("hof", ["focus", "surge"]), head("hof", ["surge", "focus"], { who: "Mate" })])).toEqual([
      "L0 arbor",
      "S0:0 surge",
      "S0:1 focus",
    ]);
    expect(asked([head("hof", ["focus", "focus"])])).toEqual(["L0 arbor", "S0:0 surge"]);
  });

  it("measure the same ship once, whatever the order of its modules", () => {
    expect(plain([head("hof", ["surge", "focus"], { who: "Mate" })])).toEqual(plain([head("hof", ["focus", "surge"])]));
  });
});

describe("the best swaps", () => {
  const swap = (target: string, id: string): Swap => ({ target, head: 0, id, was: null, lasers: [] });
  const now: Figures = { main: 50, second: 80 };
  const all = [
    { swap: swap("L0", "a"), to: { main: 60, second: 70 } },
    { swap: swap("L0", "b"), to: { main: 58, second: 90 } },
    { swap: swap("S0:0", "c"), to: { main: 55, second: 80 } },
    { swap: swap("S1:0", "c"), to: { main: 57, second: 80 } },
    { swap: swap("S2:0", "d"), to: { main: 51, second: 84 } },
    { swap: swap("S3:0", "e"), to: undefined },
  ];
  const names = (list: Swap[]) => list.map((s) => `${s.target} ${s.id}`);

  it("are the best per part, a new part once, where it does best", () => {
    expect(names(bestSwaps(all, now, "main", { least: 2, most: 3 }))).toEqual(["L0 a", "S1:0 c"]);
  });

  it("leave out what another list has already", () => {
    expect(names(bestSwaps(all, now, "second", { least: 3, most: 3, skip: [swap("L0", "b")] }))).toEqual(["S2:0 d"]);
  });

  it("are none while nothing is measured", () => {
    expect(bestSwaps([{ swap: swap("L0", "a"), to: undefined }], now, "main", { least: 2, most: 3 })).toEqual([]);
  });
});

describe("a try-out", () => {
  const saved = [head("hof", ["focus", "surge"])];

  it("names the one part it changed", () => {
    expect(tryWords(catalog, saved, saved)).toEqual({ name: "As saved", detail: "" });
    expect(tryWords(catalog, saved, [head("hof", ["focus", "focus"])])).toEqual({ name: "focus", detail: "for surge" });
    expect(tryWords(catalog, saved, [head("hof", ["surge"])])).toEqual({ name: "Empty", detail: "for focus" });
    expect(tryWords(catalog, saved, [head("hof", ["focus", "surge"], { quality: 900 })])).toEqual({ name: "hof", detail: "crafted at 900" });
  });

  it("counts a laser with fewer slots as one change", () => {
    expect(tryWords(catalog, saved, [head("arbor", ["focus"])])).toEqual({ name: "arbor", detail: "for hof" });
  });

  it("counts several", () => {
    expect(tryWords(catalog, saved, [head("arbor", ["filter"])]).name).toBe("2 changes");
  });

  it("marks the slot that changed, not the module that moved up", () => {
    expect(changedSlots(saved[0], head("hof", ["surge"]), 2)).toEqual([false, true]);
    expect(changedSlots(saved[0], head("hof", ["focus", "focus"]), 2)).toEqual([false, true]);
    expect(changedSlots(saved[0], head("hof", ["focus", "surge"]), 2)).toEqual([false, false]);
    expect(changedSlots(undefined, head("hof", ["focus"]), 2)).toEqual([true, false]);
  });
});

describe("the modules a smaller laser had no room for", () => {
  const saved = [head("hof", ["focus", "surge"])];

  it("come back with a laser that has", () => {
    expect(withSpares(catalog, saved, [head("arbor", ["focus"])], 0)[0].modules).toEqual(["focus", "surge"]);
    expect(withSpares(catalog, saved, [head("arbor", ["filter"])], 0)[0].modules).toEqual(["filter", "surge"]);
  });

  it("stay off where a slot was emptied, on an equal laser and on a new head", () => {
    for (const lasers of [[head("arbor")], [head("hof", ["focus"])]]) expect(withSpares(catalog, saved, lasers, 0)).toBe(lasers);
    const added = [...saved, head("arbor", ["focus"])];
    expect(withSpares(catalog, saved, added, 1)).toBe(added);
  });
});
