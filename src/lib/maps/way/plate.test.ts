import { describe, expect, it } from "vitest";
import type { OverlayNavView } from "$lib/bindings";
import { EXAMPLE, arrowOf, brakeOf, groundIn, heightOf, leadOf, profileOf } from "./plate";

const flat = (hits: number | null = null) => ({
  step: 100,
  ground: Array(11).fill(0),
  peaks: Array(11).fill(0),
  ship: Array(11).fill(200),
  hits,
});

describe("the navigation plate", () => {
  it("counts down to the brakes shortly before, then says how far it takes", () => {
    expect(brakeOf({ brake: "later", inS: 84, way: 5200 })).toBeNull();
    expect(brakeOf({ brake: "later", inS: 24, way: 5200 })).toEqual({ label: "Brake in", value: "0:24", tone: "calm" });
    expect(brakeOf({ brake: "soon", inS: 8.4, way: 5200 })?.tone).toBe("soon");
    expect(brakeOf({ brake: "now", inS: 0, way: 5200 })).toEqual({ label: "Stops in", value: "5.2 km", tone: "now" });
    expect(brakeOf({ brake: "away", inS: null, way: 0 })).toBeNull();
    expect(brakeOf(null)).toBeNull();
  });

  it("warns of ground in the way, not of the ground to land on", () => {
    const way = { distance: 10_000, bearing: 0, turn: 0, arrival: 100 };
    const into = (hits: number | null, w: Partial<typeof way> | { arrival: null } = {}) => groundIn({ ...EXAMPLE, ahead: flat(hits), way: { ...way, ...w }, sure: 500 });
    expect(into(null)).toBeNull();
    expect(into(4_000)).toBe(4_000);
    expect(into(9_500)).toBeNull();
    // So fast that there is no landing there.
    expect(into(9_500, { arrival: 12 })).toBe(9_500);
    // Not on the way to the target.
    expect(into(9_500, { arrival: null })).toBe(9_500);
  });

  it("says how high to travel, and when to go down", () => {
    expect(heightOf({ high: 24_000, go: "up" })).toEqual({ value: "24 km", go: "up" });
    expect(heightOf({ high: 7_500, go: "stay" })).toMatchObject({ value: "7.5 km", go: null });
    expect(heightOf({ high: 312, go: "down" })).toMatchObject({ value: "310 m", go: "down" });
    expect(heightOf(null)).toBeNull();
  });

  it("says why there is no way", () => {
    expect(leadOf(EXAMPLE)).toBe("14° right");
    const none: OverlayNavView = { ...EXAMPLE, way: null };
    expect(leadOf(none)).toBe("Position not known");
    expect(leadOf({ ...none, elsewhere: true })).toBe("On another body");
  });

  it("names no direction once the target is nearer than the position is sure", () => {
    const near: OverlayNavView = { ...EXAMPLE, way: { ...EXAMPLE.way!, distance: 230, turn: 178 }, sure: 3000 };
    expect([leadOf(near), arrowOf(near)]).toEqual(["Close by", null]);
    expect(leadOf({ ...near, sure: 200 })).toBe("178° right");
  });

  it("draws flat ground flat, the ship above it", () => {
    const p = profileOf(flat(), { ...EXAMPLE, way: null, stop: null }, 100, 100);
    expect(p.reach).toBe(1000);
    expect(p.ground.startsWith("M0 92L10 92")).toBe(true);
    expect(p.ship.startsWith("M0 50L10 50")).toBe(true);
    expect([p.hit, p.brake, p.target]).toEqual([null, null, null]);
  });

  it("marks where to brake, the target and the ground in the way", () => {
    const view: OverlayNavView = {
      ...EXAMPLE,
      way: { distance: 800, bearing: 0, turn: 0, arrival: 10 },
      stop: { brake: "later", inS: 5, way: 300 },
    };
    const p = profileOf(flat(700), view, 100, 100);
    expect(p.target).toBeCloseTo(80);
    expect(p.brake).toBeCloseTo(50);
    expect(p.hit).toEqual({ x: 70, y: 50 });
    // Past the box, or already braking: no mark.
    expect(profileOf(flat(), { ...view, way: { ...view.way!, distance: 5000 } }, 100, 100).target).toBeNull();
    expect(profileOf(flat(), { ...view, stop: { brake: "now", inS: 0, way: 900 } }, 100, 100).brake).toBeNull();
  });
});
