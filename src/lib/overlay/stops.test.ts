import { describe, expect, it } from "vitest";
import { bestOf, EXAMPLE, sidesOf, soonest } from "./stops";

describe("the side a ship stops soonest with", () => {
  it("is mostly one, and all that are as good", () => {
    expect(soonest(EXAMPLE)).toEqual(["tail"]);
    expect(soonest({ ...EXAMPLE, tail: 1840 })).toEqual(["tail", "left", "right", "bottom"]);
  });
});

describe("the stopping distances as the plate has them", () => {
  it("name the side that takes the least", () => {
    expect(bestOf(EXAMPLE)).toEqual({ way: 1037, word: "tail first" });
    const sideways = { ...EXAMPLE, tail: 3000, bottom: 2000 };
    expect(bestOf(sideways).word).toBe("either side first");
  });

  it("are all in one unit", () => {
    expect(sidesOf(EXAMPLE)).toMatchObject({ nose: "3.2", tail: "1.0" });
    expect(sidesOf({ ...EXAMPLE, tail: 184 })).toMatchObject({ nose: "3190", tail: "180" });
  });
});
