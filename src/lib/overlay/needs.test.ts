import { describe, expect, it } from "vitest";
import { EXAMPLE, needsOf } from "./needs";

describe("the thirst and hunger chips", () => {
  it("says how full a drink made, and when the other turns red", () => {
    const [thirst, hunger] = needsOf(EXAMPLE);
    expect(thirst).toMatchObject({ figure: "69 %", tone: "calm", was: 31, came: 38 });
    expect(hunger).toMatchObject({ figure: "30 min", tone: "low", was: 38, came: 0 });
  });

  it("shows only the one that has something to say", () => {
    expect(needsOf({ ...EXAMPLE, thirst: null }).map((n) => n.id)).toEqual(["hunger"]);
  });

  it("colours a value as the game does", () => {
    const tone = (level: number) => needsOf({ thirst: { level, gain: null, soon: null }, hunger: null })[0].tone;
    expect([40, 39, 25, 24].map(tone)).toEqual(["calm", "low", "low", "red"]);
  });
});
