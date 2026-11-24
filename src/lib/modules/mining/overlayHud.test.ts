import { describe, expect, it } from "vitest";
import type { GuideView } from "$lib/bindings";
import type { Step } from "./format";
import { instruction, marks, settingOf } from "./overlayHud";

// The board's laranite rock (OverlayArc4): full power up to 48 %, the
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

describe("the overlay's mining marks", () => {
  it("reads the setting a step names", () => {
    expect(settingOf("Up to 100%")).toEqual({ kind: "pct", pct: 100 });
    expect(settingOf("Up at minimum")).toEqual({ kind: "min" });
    expect(settingOf("Keep the beam off")).toEqual({ kind: "off" });
    expect(settingOf("It will overcharge")).toBeNull();
  });

  it("marks where the setting changes, as the board places them", () => {
    expect(marks(steps, g)).toEqual([
      { at: 0.48, label: "59", hue: "good" },
      { at: 0.67, label: "min", hue: "warn" },
      { at: 0.79, label: "off", hue: "warn" },
    ]);
  });

  it("has no marks for a rock out of reach", () => {
    expect(marks(steps, { ...g, balance: null })).toEqual([]);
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
