import { describe, expect, it } from "vitest";
import type { GuideView } from "$lib/bindings";
import { listed, steps } from "./format";

// Only what steps() reads; the rest of the guide doesn't matter to the bar.
const guide = (g: Partial<GuideView>) =>
  ({
    balance: 0.48,
    windowLow: 0.5,
    windowHigh: 0.7,
    windowLowOff: 0.5,
    windowHighOff: 0.7,
    throttleMinimum: 0.2,
    fullUntil: null,
    climb: [],
    safeClimb: 0.77,
    keepLow: 0.52,
    keepHigh: 0.48,
    tooMuchPower: false,
    keepOnBelow: null,
    lostFrom: null,
    ...g,
  }) as GuideView;

describe("the charge bar's steps", () => {
  // Playtest 2026-12-09: a ladder of 10 % steps could not be followed.
  it("climb in two rows at most", () => {
    const s = steps(guide({ fullUntil: 0.35 }));
    expect(s.filter((x) => x.tone === "climb").map((x) => [x.to, x.act])).toEqual([
      [0.35, "Up to 100%"],
      [0.5, "Up to 77%"],
    ]);
    expect(s.filter((x) => x.tone === "good").map((x) => x.act)).toEqual(["Keep at 52%", "Keep at 48%"]);
  });

  it("climb in one row where full power doesn't last", () => {
    const s = steps(guide({}));
    expect(s.filter((x) => x.tone === "climb").map((x) => x.act)).toEqual(["Up to 77%"]);
  });

  it("open at the minimum with too much power", () => {
    const s = steps(guide({ tooMuchPower: true, safeClimb: 0.2, keepLow: null, keepHigh: null }));
    expect(s.map((x) => x.act)).toEqual(["Up at minimum", "Fire at minimum", "Cut the beam", "Keep the beam off"]);
  });

  it("name the opening setting where the minimum would take too long", () => {
    const s = steps(guide({ tooMuchPower: true, safeClimb: 0.32, keepLow: null, keepHigh: null }));
    expect(s[0].act).toBe("Up to 32%");
  });
});

describe("listed", () => {
  it("shows every name up to three, then counts the rest", () => {
    expect(listed(["A", "B", "C"])).toBe("A, B, C");
    expect(listed(["A", "B", "C", "D", "E"])).toBe("A, B, C +2");
  });
});
