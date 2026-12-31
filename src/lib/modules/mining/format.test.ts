import { describe, expect, it } from "vitest";
import type { GuideView } from "$lib/bindings";
import { crackTitle, listed, steps, whereOf } from "./format";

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

describe("the plan's title", () => {
  it("is the one thing to do, or why it can't be done", () => {
    const title = (g: GuideView) => crackTitle(g, steps(g));
    expect(title(guide({}))).toBe("Keep at 48–52%");
    expect(title(guide({ tooMuchPower: true, keepLow: null, keepHigh: null }))).toBe("Pulse at minimum");
    expect(title(guide({ balance: null, keepLow: null, keepHigh: null }))).toBe("Can't raise the charge");
  });
});

describe("listed", () => {
  it("shows every name up to three, then counts the rest", () => {
    expect(listed(["A", "B", "C"])).toBe("A, B, C");
    expect(listed(["A", "B", "C", "D", "E"])).toBe("A, B, C +2");
  });
});

describe("whereOf", () => {
  const area = (name: string, places: string[]) => ({
    name,
    places: places.map((n) => ({ id: n, name: n })),
  });

  it("names a moon or a belt by its name, not its many places", () => {
    expect(whereOf([area("Fairo", ["Fairo"]), area("Aaron Halo", ["Mining Base #01K-I43", "Mining Base #0YX-O7Z"])])).toBe(
      "Fairo, Aaron Halo",
    );
  });

  it("spells out the points behind a record's name", () => {
    const cool = area("Pyro Cool01", ["PYR5 L1", "PYR5 L2", "PYR5 L3", "PYR5 L4", "PYR5 L5"]);
    expect(whereOf([cool])).toBe("PYR5 L1 to L5");
    expect(whereOf([area("Lagrange E", ["CRU L1-A", "CRU L2-A", "CRU L2-B", "HUR L3-A"]), cool])).toBe(
      "CRU L1-A, L2-A, L2-B, HUR L3-A, PYR5 L1 to L5",
    );
  });

  it("says the claims beside the points, and a point only once", () => {
    const low = area("Asteroid Cluster Low Yield", ["MIC L2-C", "Mining Claim #05D-PZR"]);
    const c = area("Lagrange C", ["MIC L1", "MIC L2-C", "Mining Claim #05D-PZR"]);
    expect(whereOf([low, c])).toBe("Asteroid Cluster Low Yield, MIC L1, L2-C, mining claims");
  });
});
