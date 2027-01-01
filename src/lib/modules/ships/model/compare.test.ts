import { describe, expect, it } from "vitest";
import type { ShipPageView, SlotView } from "$lib/bindings";
import { compareParts, compareRow, metresWide, type Row, type Side } from "./compare";

const row = (better: 1 | -1 | 0, values: (number | null)[]): [Row, Side[]] => [
  { key: "x", label: "X", better, get: (s) => (s as unknown as { v: number | null }).v, fmt: (v) => v.toFixed(0) },
  values.map((v) => ({ v }) as unknown as Side),
];
const part = (item: string, system: string, itemType = "Shield") => ({ path: [item], item, name: item, size: 1, system, itemType, children: [] }) as unknown as SlotView;
const page = (...slots: SlotView[]) => ({ slots }) as unknown as ShipPageView;

describe("compare", () => {
  it("marks the best, high or low", () => {
    expect(compareRow(...row(1, [10, 30, null]))?.cells.map((c) => [c.text, c.best])).toEqual([["10", false], ["30", true], ["–", false]]);
    expect(compareRow(...row(-1, [10, 30]))?.cells.map((c) => c.best)).toEqual([true, false]);
  });
  it("marks nothing when all are alike, and leaves out a row of nothing", () => {
    const same = compareRow(...row(1, [20.1, 20.2]))!;
    expect([same.differs, same.cells.some((c) => c.best)]).toEqual([false, false]);
    expect(compareRow(...row(1, [0, null]))).toBeNull();
  });
  it("counts the same parts and sees what differs", () => {
    const rows = compareParts([page(part("a", "shields"), part("a", "shields"), part("c", "coolers")), page(part("b", "shields"), part("c", "coolers"))]);
    expect(rows.map((r) => [r.id, r.differs, r.sides.map((l) => l.map((x) => `${x.count}${x.item}`).join())])).toEqual([
      ["shields", true, ["2a", "1b"]],
      ["coolers", false, ["1c", "1c"]],
    ]);
  });
  it("finds one scale that holds the longest and the widest", () => {
    expect(metresWide([[20, 50, 10], [80, 40, 10]], false, 1)).toEqual({ wide: 80 * 1.08, step: 20 });
    expect(metresWide([[20, 50, 10], null], true, 2).wide).toBeCloseTo(54);
  });
});
