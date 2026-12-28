import { describe, expect, it } from "vitest";
import { EXAMPLE, lasting, needsOf } from "./needs";

describe("the thirst and hunger strip", () => {
  it("says what a drink did and how long it lasts", () => {
    const [thirst, hunger] = needsOf(EXAMPLE);
    expect(thirst).toMatchObject({ level: "69 %", gain: "+38", until: "Red in", lasts: "1 h 05", tone: "calm", was: 31, came: 38 });
    expect(hunger).toMatchObject({ level: "47 %", gain: null, lasts: "50 min", was: 47, came: 0 });
  });

  it("colours a value as the game does", () => {
    const tone = (level: number) => needsOf({ ...EXAMPLE, thirst: { level, gain: null, lasts: 5, holds: false } })[0];
    expect([40, 39, 25, 24].map((l) => tone(l).tone)).toEqual(["calm", "low", "low", "red"]);
    expect(tone(24).until).toBe("Empty in");
  });

  it("writes minutes and hours", () => {
    expect([0, 1, 59, 60, 170].map(lasting)).toEqual(["< 1 min", "1 min", "59 min", "1 h 00", "2 h 50"]);
  });
});
