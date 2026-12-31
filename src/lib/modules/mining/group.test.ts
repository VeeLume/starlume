import { describe, expect, it } from "vitest";
import type { ComfortView, EvalView, LaserInputView } from "$lib/bindings";
import { bestCompany, bestVolley, cracksOf, firingSets, groupComfort, named, together, type Mate } from "./group";
import type { Figures } from "./swaps";

const solve = (dist: string, ...counts: number[][]): ComfortView => ({
  dist,
  classes: { easy: 0, manageable: 0, hard: 0, tooMuchPower: 0, impossible: 0 },
  bars: counts.map((c, i) => ({ from: i, to: i + 1, counts: c })),
});
const laser = (id: string, owner: number, over: Partial<LaserInputView> = {}): LaserInputView => ({
  laser: id,
  modules: [],
  owner,
  who: null,
  crew: null,
  distanceM: null,
  off: false,
  ...over,
});

describe("who fires", () => {
  it("is every set of up to six ships", () => {
    expect(firingSets(1)).toEqual([[0]]);
    expect(firingSets(3)).toEqual([[0], [1], [2], [0, 1], [0, 2], [1, 2], [0, 1, 2]]);
    expect(firingSets(6)).toHaveLength(63);
  });

  it("is a few at most, or everyone, when there are more", () => {
    expect(firingSets(8)).toHaveLength(8 + 28 + 56 + 1);
    expect(firingSets(11)).toHaveLength(11 + 55 + 1);
    expect(firingSets(11).at(-1)).toHaveLength(11);
  });
});

describe("ships together", () => {
  it("are one ship each, a ship's own heads kept together", () => {
    const l = together([[laser("a", 4), laser("b", 4)], [laser("c", 2, { who: "Mika", crew: "x", off: true })]]);
    expect(l.lasers.map((x) => [x.laser, x.owner, x.who, x.crew, x.off])).toEqual([
      ["a", 0, null, null, false],
      ["b", 0, null, null, false],
      ["c", 1, null, null, false],
    ]);
  });
});

describe("a group on every rock", () => {
  // Counts: too much power, easy, manageable, hard, can't break.
  const you = [solve("x", [4, 6, 0, 0, 0], [0, 0, 0, 0, 10]), solve("a", [0, 1, 1, 0, 0])];
  const mate = [solve("a", [0, 0, 0, 2, 0]), solve("x", [0, 3, 5, 2, 0], [0, 0, 1, 4, 5])];

  it("takes the best of each bar, whatever order the solves come in", () => {
    const g = groupComfort(you, cracksOf(you), [cracksOf(you), cracksOf(mate)]);
    expect(g.map((c) => c.dist)).toEqual(["a", "x"]);
    expect(g[0].bars[0].counts).toEqual([0, 2, 0, 0, 0]);
    expect(g[1].bars.map((b) => b.counts)).toEqual([
      [0, 6, 2, 2, 0],
      [0, 0, 1, 4, 5],
    ]);
    expect(g[1].classes).toEqual({ tooMuchPower: 0, easy: 0.3, manageable: 0.15, hard: 0.3, impossible: 0.25 });
  });

  it("never does worse than you alone", () => {
    const g = groupComfort(you, cracksOf(you), [cracksOf(you)]);
    expect(g[1].bars[0].counts).toEqual([0, 6, 0, 4, 0]);
  });
});

describe("a group on one rock", () => {
  const e = (controlled: number | null, margin = 1) => ({ margin, difficulty: controlled === null ? null : { controlled } }) as unknown as EvalView;
  const best = (...tried: [number[], EvalView | null][]) => bestVolley(tried.map(([set, x]) => ({ set, eval: x })))?.set;

  it("fires with the ships that crack it cleanest, and no more than it takes", () => {
    expect(best([[0], e(0.4)], [[1], e(0.9)], [[0, 1], e(0.6)])).toEqual([1]);
    expect(best([[0, 1, 2], e(1)], [[0, 1], e(0.998)])).toEqual([0, 1]);
  });

  it("says who comes closest when nobody cracks it", () => {
    expect(best([[0], e(null, 0.1)], [[0, 1], e(null, 0.6)], [[1], null])).toEqual([0, 1]);
    expect(best([[0, 1], e(null, 0.9)], [[0], e(0, 1.2)])).toEqual([0]);
    expect(best([[0], null])).toBeUndefined();
  });
});

describe("the best company", () => {
  const mates: Mate[] = ["Ash", "Juno", "Mika", "Wren"].map((owner) => ({ id: owner[0], owner }));
  const from = (by: Record<string, number>) => (ids: string[]): Figures | undefined => (by[ids.join("")] === undefined ? undefined : { main: by[ids.join("")], second: 0 });
  const singles = { A: 76, J: 51, M: 82, W: 71 };
  const pairs = { AJ: 80, AM: 93, AW: 80, JM: 83, JW: 77, MW: 91 };

  it("names another person only when it is worth one", () => {
    const { best, done } = bestCompany(mates, 45, from({ ...singles, ...pairs, AJM: 94, AJW: 80, AMW: 94, JMW: 91 }));
    expect(best.map((b) => b.ids.join(""))).toEqual(["M", "AM"]);
    expect(done).toBe(true);
  });

  it("asks for pairs once every single one is measured", () => {
    const { J: _, ...some } = singles;
    expect(bestCompany(mates, 45, from(some))).toEqual({ best: [], asked: [["A"], ["J"], ["M"], ["W"]], done: false });
    const next = bestCompany(mates, 45, from(singles));
    expect(next.best.map((b) => b.ids)).toEqual([["M"]]);
    expect(next.asked).toHaveLength(4 + 6);
  });

  it("has nobody fly two ships", () => {
    const two = [...mates.slice(0, 1), { id: "A2", owner: "Ash" }];
    expect(bestCompany(two, 0, () => ({ main: 50, second: 0 })).asked).toEqual([["A"], ["A2"]]);
  });

  it("names nobody when nobody helps", () => {
    expect(bestCompany(mates, 100, () => ({ main: 100, second: 0 })).best).toEqual([]);
    expect(bestCompany([], 40, () => undefined)).toEqual({ best: [], asked: [], done: true });
  });
});

describe("the group's name", () => {
  it("lists three others and counts more", () => {
    expect(named([])).toBe("You");
    expect(named(["Mika"])).toBe("You and Mika");
    expect(named(["Ash", "Juno", "Mika"])).toBe("You, Ash, Juno and Mika");
    expect(named(["Ash", "Juno", "Mika", "Wren"])).toBe("You and 4 others");
  });
});
