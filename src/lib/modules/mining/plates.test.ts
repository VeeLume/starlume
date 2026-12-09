import { describe, expect, it } from "vitest";
import { EXAMPLE, fadeTile, statusOf, titleOre } from "./plates";

describe("the mining plates", () => {
  it("say what the layer waits for", () => {
    expect(statusOf({ kind: "look" })).toEqual({ tone: "wait", text: "Scan the rock", aside: "" });
    expect(statusOf({ kind: "reading", agreed: 1 }).aside).toBe("1 of 2");
    expect(statusOf({ kind: "reading", agreed: 0 }).aside).toBe("");
    expect(statusOf({ kind: "unreadable" }).tone).toBe("warn");
    // the game's own scan came back all inert: say so, not "can't read"
    expect(statusOf({ kind: "incomplete" }).text).toContain("scan again");
    expect(statusOf({ kind: "shown", at: 0 }).text).toBe("Checked");
  });

  it("say where the power fades only for a rock the lasers are too strong for", () => {
    const range = { fullM: 40, zeroM: 45, powerShare: 1, backOff: null };
    expect(fadeTile(range, true)).toEqual({ value: "40–45 m", label: "back off, power fades" });
    expect(fadeTile(range, false)).toBeNull();
    expect(fadeTile(null, true)).toBeNull();
  });

  it("write an ore as a name", () => {
    expect(titleOre("COPPER (ORE)")).toBe("Copper");
    expect(titleOre("")).toBe("");
  });

  it("show only the facts the player picked", () => {
    const none = EXAMPLE.rock(new Set());
    expect([none.mass, none.verdict, none.tries, none.composition, none.rows]).toEqual([null, null, null, null, null]);
    expect(none.tiles).toEqual([]);
    const some = EXAMPLE.rock(new Set(["mass", "time", "composition"]));
    expect(some.mass).toBe("13,481 t");
    expect(some.tiles.map((t) => t.label)).toEqual(["to crack"]);
    expect(some.composition?.length).toBe(4);
  });
});
