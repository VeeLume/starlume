import { describe, expect, it } from "vitest";
import { isOn, show, shows, turn } from "./pieces";

const base = {
  overlay_layers: ["mining", "nav"],
  overlay_mining: { rock: true, rock_facts: ["steps", "scu"], live: true, live_facts: ["charge"], ships_only: true },
  overlay_nav: { hidden: [] as string[] },
  overlay_needs: { hidden: [] as string[], keep: false },
  overlay_warnings: null as string[] | null,
  overlay_hidden: [] as string[],
};

describe("the switches of the Overlay page", () => {
  it("stop reading the screen once neither the rock nor the laser shows", () => {
    const one = { ...base, ...turn("rock", false, base) };
    expect([isOn("rock", one), isOn("laser", one), one.overlay_layers.includes("mining")]).toEqual([false, true, true]);
    const none = { ...one, ...turn("laser", false, one) };
    expect(none.overlay_layers).not.toContain("mining");
    // Turned on again it brings back only itself.
    const back = { ...none, overlay_mining: base.overlay_mining };
    const rock = { ...back, ...turn("rock", true, back) };
    expect([isOn("rock", rock), isOn("laser", rock)]).toEqual([true, false]);
  });

  it("keep the warnings as they were when the course changes", () => {
    const off = { ...base, ...turn("course", false, base) };
    expect([isOn("course", off), isOn("brake", off), isOn("pull", off)]).toEqual([false, true, true]);
    const chart = { ...base, ...show("course", "chart", false, base) };
    expect([shows("course", "chart", chart), isOn("down", chart), isOn("pull", chart)]).toEqual([false, true, true]);
    const brake = { ...base, ...turn("brake", false, base) };
    expect(["pull", "brake", "down"].map((w) => isOn(w as "pull", brake))).toEqual([true, false, true]);
  });

  it("leave out one fact and keep what they do not know", () => {
    const steps = { ...base, ...show("rock", "steps", false, base) };
    expect(steps.overlay_mining.rock_facts).toEqual(["scu"]);
    const sides = { ...base, ...show("stops", "sides", false, base) };
    expect([shows("stops", "sides", sides), shows("air", "health", sides)]).toEqual([false, true]);
    expect(show("needs", "keep", true, base)).toEqual({ overlay_needs: { hidden: [], keep: true } });
  });
});
