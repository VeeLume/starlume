import { describe, expect, it } from "vitest";
import { node } from "./fixture";
import { fits, isLow, pumps, tankOf } from "./refuel";
import type { Voyage } from "./voyage";

const flying = (fuel: number, range: number, left?: number): Voyage => ({
  system: "One",
  node: null,
  pos: null,
  course: null,
  fuel,
  range,
  jump: left === undefined ? null : { from: null, to: null, goal: null, start: null, end: null, all: 50, left, arrival: null },
});

describe("where to refuel", () => {
  it("leaves out only what is known to be too small", () => {
    expect([fits(["S", "M"], "L"), fits(["S", "M", "L"], "L"), fits(["XL"], "S")]).toEqual([false, true, true]);
    expect([fits([], "L"), fits(["S"], null), fits(["S"], "")]).toEqual([true, true, true]);
  });
  it("lists what the ship reaches, the nearest first", () => {
    const [town, stop, gate] = [node("Town"), node("Stop"), node("Gate")];
    const off = new Map([[town, 30], [stop, 5], [gate, 80]]); // prettier-ignore
    const of = (range: number | null, need: string | null = null) => pumps([town, stop, gate], (n) => (n === stop ? ["S"] : []), need, (n) => off.get(n), range).map((p) => p.node.id);
    expect(of(40)).toEqual(["Stop", "Town"]);
    expect(of(40, "M")).toEqual(["Town"]);
    expect(of(null)).toEqual(["Stop", "Town", "Gate"]);
    expect(pumps([town], () => [], null, () => undefined, 40)).toEqual([]);
  });
  it("counts from the end of a jump", () => {
    expect(tankOf(flying(0.5, 100))).toEqual({ fuel: 0.5, range: 100 });
    expect(tankOf(flying(0.5, 100, 60))).toEqual({ fuel: 0.2, range: 40 });
    expect(tankOf(flying(0.5, 100, 160))).toEqual({ fuel: 0, range: 0 });
    expect(tankOf(null)).toEqual({ fuel: null, range: null });
  });
  it("is low with little in the tank and few stations left", () => {
    const reached = (...off: number[]) => off.map((off) => ({ node: node("Stop"), off }));
    const tank = { fuel: 0.2, range: 40 };
    expect([isLow(tank, reached(5, 9, 30)), isLow(tank, []), isLow(tank, reached(5, 9, 30, 31))]).toEqual([true, true, false]);
    expect(isLow({ fuel: 0.3, range: 40 }, [])).toBe(false);
    expect([isLow(tank, reached(0, 9)), isLow(tank, reached(0.0004, 9))]).toEqual([false, true]);
    expect(isLow({ fuel: null, range: null }, [])).toBe(false);
  });
});
