import { describe, expect, it } from "vitest";
import { backOff, EXAMPLE, ladderOf, shortOf, titleOre, waitOf } from "./plates";

describe("the rock and the laser over the game", () => {
  it("say what the layer waits for", () => {
    expect(waitOf({ kind: "look" })).toBe("Scan a rock");
    expect(waitOf({ kind: "reading", agreed: 1 })).toBe("Reading the scan");
    // the game's own scan came back all inert: say so, not "can't read"
    expect(waitOf({ kind: "incomplete" })).toContain("scan again");
  });

  it("say where the power fades only for a rock the lasers are too strong for", () => {
    const range = { fullM: 40, zeroM: 45, powerShare: 1, backOff: null };
    expect(backOff(range, true)).toBe("Back off, power fades at 40 to 45 m");
    expect(backOff(range, false)).toBeNull();
    expect(backOff(null, true)).toBeNull();
  });

  it("say what is missing to break a rock", () => {
    expect(shortOf({ need: 1400, power: 1000 })).toBe("Needs 1.4 times your power");
    expect(shortOf({ need: 1020, power: 1000 })).toBe("Just short of the power");
    // Enough power, and something else in the way: nothing made up.
    expect(shortOf({ need: 900, power: 1000 })).toBe("");
    expect(shortOf({ need: 900, power: 0 })).toBe("");
  });

  it("write an ore as a name", () => {
    expect(titleOre("COPPER (ORE)")).toBe("Copper");
    expect(titleOre("")).toBe("");
  });

  it("show only the facts the player picked", () => {
    const none = EXAMPLE.rock(new Set());
    expect([none.verdict, none.time, none.ladder]).toEqual([null, "", null]);
    expect(none.mass).toBe("13,481 t");
    expect(EXAMPLE.rock(new Set(["time"])).time).toBe("48 s to crack");
  });
});

describe("the laser's steps by charge", () => {
  it("name what to set and where the window is", () => {
    const l = EXAMPLE.rock(new Set(["steps"])).ladder!;
    expect(l.labels.map((x) => x.text)).toEqual(["100%", "Hold 59%", "Minimum", "Off"]);
    expect(l.labels.filter((x) => x.good).map((x) => x.text)).toEqual(["Hold 59%"]);
    expect(l.steps.at(-1)).toEqual({ from: 0.95, to: 1, tone: "bad" });
  });

  it("leave out words and numbers that would touch, never the window's", () => {
    const row = (from: number, to: number, value: string, tone: "climb" | "good" | "warn1" | "warn2") => ({ from, to, value, word: tone === "good" ? "hold" : "", tone });
    const l = ladderOf([row(0, 0.8, "100%", "climb"), row(0.8, 0.84, "40%", "good"), row(0.84, 0.92, "min", "warn1"), row(0.92, 0.97, "off", "warn2")], 0.97);
    expect(l.labels.map((x) => x.text)).toEqual(["100%", "Hold 40%"]);
    expect(l.marks).toEqual([0.8, 0.92]);
  });
});
