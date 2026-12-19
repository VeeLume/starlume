import { describe, expect, it } from "vitest";
import type { GuideView } from "$lib/bindings";
import type { Step } from "./format";
import { instruction, nextChange, overchargeAt, settingOf, stepRows } from "./overlayHud";

// The laranite rock of the first boards (OverlayArc4): full power up to 48 %, the
// window kept at 59/61, the minimum from 67 %, the beam cut from 79 %.
const steps: Step[] = [
  { from: 0, to: 0.48, tone: "climb", act: "Up to 100%", n: 1 },
  { from: 0.48, to: 0.575, tone: "good", act: "Keep at 59%", half: "low", n: 2 },
  { from: 0.575, to: 0.67, tone: "good", act: "Keep at 61%", half: "high", n: 2 },
  { from: 0.67, to: 0.79, tone: "warn1", act: "Drop to minimum", n: 3 },
  { from: 0.79, to: 0.9, tone: "warn2", act: "Cut the beam", n: 4 },
  { from: 0.9, to: 1, tone: "bad", act: "It will overcharge", n: 5 },
];
const g = { balance: 0.3, throttleMinimum: 0.1 } as GuideView;

describe("the overlay's mining steps", () => {
  it("reads the setting a step names", () => {
    expect(settingOf("Up to 100%")).toEqual({ kind: "pct", pct: 100 });
    expect(settingOf("Up at minimum")).toEqual({ kind: "min" });
    expect(settingOf("Keep the beam off")).toEqual({ kind: "off" });
    expect(settingOf("It will overcharge")).toBeNull();
  });

  it("lists a setting per row, the window's halves as one, up to the overcharge", () => {
    expect(stepRows(steps, g)).toEqual([
      { from: 0, to: 0.48, value: "100%", word: "", tone: "climb" },
      { from: 0.48, to: 0.67, value: "59%", word: "hold", tone: "good" },
      { from: 0.67, to: 0.79, value: "min", word: "", tone: "warn1" },
      { from: 0.79, to: 0.9, value: "off", word: "", tone: "warn2" },
    ]);
  });

  it("keeps a pulsed window's two settings apart", () => {
    const pulsed: Step[] = [
      { from: 0, to: 0.5, tone: "climb", act: "Up at minimum", n: 1 },
      { from: 0.5, to: 0.6, tone: "good", act: "Fire at minimum", half: "low", n: 2 },
      { from: 0.6, to: 0.7, tone: "good", act: "Cut the beam", half: "high", n: 2 },
      { from: 0.7, to: 1, tone: "warn2", act: "Keep the beam off", n: 3 },
    ];
    expect(stepRows(pulsed, g).map((r) => [r.value, r.from, r.to])).toEqual([
      ["min", 0, 0.6],
      ["off", 0.6, 1],
    ]);
  });

  it("has no rows for a rock out of reach", () => {
    expect(stepRows(steps, { ...g, balance: null })).toEqual([]);
  });

  it("says what changes next, then the overcharge", () => {
    const rows = stepRows(steps, g);
    const over = overchargeAt(steps);
    expect(nextChange(rows, over, 0.41)).toEqual({ value: "59%", at: 0.48 });
    expect(nextChange(rows, over, 0.55)).toEqual({ value: "min", at: 0.67 });
    expect(nextChange(rows, over, 0.81)).toEqual({ overcharge: 0.9 });
    expect(nextChange(rows, over, 0.95)).toBeNull();
  });
});

describe("the overlay's mining instruction", () => {
  it("goes up, down or holds against the live throttle", () => {
    expect(instruction(steps, g, 0.3, 20)).toMatchObject({ dir: "up", value: "100%" });
    expect(instruction(steps, g, 0.5, 100)).toMatchObject({ dir: "down", value: "59%" });
    expect(instruction(steps, g, 0.5, 60)).toMatchObject({ dir: "hold", value: "59%", word: "hold" });
    expect(instruction(steps, g, 0.7, 59)).toMatchObject({ dir: "down", value: "min" });
    expect(instruction(steps, g, 0.7, 10)).toMatchObject({ dir: "hold", value: "min" });
    expect(instruction(steps, g, 0.85, 10)).toMatchObject({ dir: "down", value: "off" });
    expect(instruction(steps, g, 0.95, 10)).toMatchObject({ dir: "down", value: "off" });
  });

  it("names the setting alone while the throttle doesn't read", () => {
    expect(instruction(steps, g, 0.3, null)).toMatchObject({ dir: "hold", value: "100%", word: "" });
  });

  it("says skip for a rock out of reach", () => {
    expect(instruction(steps, { ...g, balance: null }, 0.3, 20)).toMatchObject({ value: "skip" });
  });
});
