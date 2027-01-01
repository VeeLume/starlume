import { describe, expect, it } from "vitest";
import { POINT, along, ends, middle, rate } from "./rating";

const CLASS = [100, 120, 140, 160, 200, 260, 300, 400, 800];

describe("a rating", () => {
  it("is 5 in the middle of its class, and the same factor is always the same step", () => {
    const mid = middle(CLASS)!;
    expect(mid).toBe(200);
    expect(rate(200, mid, POINT.dps)).toBe(5);
    expect(rate(400, mid, POINT.dps)).toBe(7);
    expect(rate(800, mid, POINT.dps)).toBe(9);
    expect(rate(100, mid, POINT.dps)).toBe(3);
  });
  it("counts down where less is better", () => {
    expect(rate(110, 100, POINT.part, true)).toBe(4);
    expect(rate(110, 100, POINT.part)).toBe(6);
  });
  it("ends at 1 and 10, and is none without a value or enough to compare with", () => {
    expect(rate(1e9, 200, POINT.dps)).toBe(10);
    expect(rate(1, 200, POINT.dps)).toBe(1);
    expect(rate(0, 200, POINT.dps)).toBeNull();
    expect(middle([1, 2, 3])).toBeNull();
    expect(rate(5, middle([1, 2, 0, null]), POINT.dps)).toBeNull();
  });
  it("moves by a point at most when one odd ship joins", () => {
    for (const v of CLASS) expect(Math.abs(rate(v, middle([...CLASS, 90000]), POINT.dps)! - rate(v, middle(CLASS), POINT.dps)!)).toBeLessThanOrEqual(1);
  });
  it("stands on a bar by its factor", () => {
    const e = ends(CLASS)!;
    expect(along(e.low, e)).toBe(0);
    expect(along(e.high, e)).toBe(1);
    expect(along(Math.sqrt(e.low * e.high), e)).toBeCloseTo(0.5);
    expect(along(null, e)).toBeNull();
  });
});
