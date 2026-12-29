import { describe, expect, it } from "vitest";
import { EXAMPLE, soonest } from "./stops";

describe("the side a ship stops soonest with", () => {
  it("is mostly one, and all that are as good", () => {
    expect(soonest(EXAMPLE)).toEqual(["tail"]);
    expect(soonest({ ...EXAMPLE, tail: 1840 })).toEqual(["tail", "left", "right", "bottom"]);
  });
});
