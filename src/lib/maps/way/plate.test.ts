import { describe, expect, it } from "vitest";
import type { OverlayNavView } from "$lib/bindings";
import { EXAMPLE, EXAMPLE_AHEAD, EXAMPLE_DOWN, EXAMPLE_PULL, arrowOf, brakeOf, countOf, descentOf, downOf, groundIn, heightOf, leadOf, overOf, profileOf } from "./plate";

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
    expect(brakeOf({ brake: "later", inS: 24, way: 5200 })).toEqual({ label: "brake in", value: "0:24", tone: "calm" });
    expect(brakeOf({ brake: "soon", inS: 8.4, way: 5200 })?.tone).toBe("soon");
    expect(brakeOf({ brake: "now", inS: 0, way: 5200 })).toEqual({ label: "stops in", value: "5.2 km", tone: "now" });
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
    // Led down to it, the ground is where one levels off, until it is close.
    const led = (hits: number, on = true) => groundIn({ ...EXAMPLE_DOWN, ahead: flat(hits), way: { ...way }, sure: 30 }, on);
    expect([led(4_000), led(4_000, false), led(400)]).toEqual([null, 4_000, 400]);
    // Not on the way to the target.
    expect(into(9_500, { arrival: null })).toBe(9_500);
  });

  it("says how high to travel, and when to go down", () => {
    expect(heightOf({ high: 24_000, go: "up" })).toEqual({ value: "24 km", go: "up" });
    expect(heightOf({ high: 7_500, go: "stay" })).toMatchObject({ value: "7.5 km", go: null });
    expect(heightOf({ high: 312, go: "down" })).toMatchObject({ value: "310 m", go: "down" });
    expect(heightOf(null)).toBeNull();
  });

  it("counts down to the way down", () => {
    const a = { ...EXAMPLE_DOWN.approach!, phase: "ahead" as const, angle: 20 };
    const count = (inS: number | null, height = EXAMPLE.height) => countOf({ ...EXAMPLE, height, approach: { ...a, inS } });
    expect(count(null)).toBeNull();
    expect(count(130)).toBeNull();
    expect(count(45)).toEqual({ label: "go down in", value: "0:45", tone: "calm" });
    expect(count(8)?.tone).toBe("soon");
    // The height to travel at is over: it says how long that still is.
    expect(count(130, { high: 100, go: "land" })?.value).toBe("2:10");
    expect(countOf(EXAMPLE_DOWN)).toBeNull();
  });

  it("says how steep and how fast to go down", () => {
    const a = EXAMPLE_DOWN.approach!;
    expect(downOf(null)).toBeNull();
    expect(downOf({ ...a, angle: 27.4, flown: 41 })).toEqual({ angle: "27° down", off: "up", speed: { label: "at most", value: "380 m/s" }, fast: false, go: false });
    expect(downOf({ ...a, angle: 28, flown: 2, speed: null })).toMatchObject({ off: "down", speed: { value: "Any" }, go: true });
    expect(downOf({ ...a, angle: -6, flown: -4 })).toMatchObject({ angle: "6° up", off: null });
    expect(downOf({ ...a, phase: "in", angle: 0.2, flown: null })).toMatchObject({ angle: "Level", off: null, go: false });
    // Late, it is as steep as that takes.
    expect(downOf({ ...a, angle: 71, flown: 70 })).toMatchObject({ angle: "71° down", off: null });
    // The target behind, and before it is time.
    expect(downOf({ ...a, angle: null, flown: 60 })).toMatchObject({ angle: "–", off: null, go: false });
    expect(downOf({ ...a, phase: "ahead" })).toBeNull();
    expect([overOf(23.4), overOf(238), overOf(6_100)]).toEqual(["23 m", "240 m", "6.1 km"]);
  });

  it("draws the way down from the ship to the target", () => {
    const a = { ...EXAMPLE_DOWN.approach!, ground: [0, 0, 0], path: [1000, 500, 0], ship: [], step: 500 };
    const d = descentOf(a, 1000, 100, 100);
    expect(d.path).toBe("M0 8L50 50L100 92");
    expect(d.ground).toBe("M0 92L50 92L100 92L100 100L0 100Z");
    expect([d.ship, d.target]).toEqual(["", 99]);
    // Nearly over it the picture goes on past the target.
    expect(descentOf(a, 250, 100, 100).target).toBe(25.5);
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

describe("the Overlay page's examples", () => {
  it("show each chart at its moment, and none on the way", () => {
    expect([groundIn(EXAMPLE), downOf(EXAMPLE.approach)]).toEqual([null, null]);
    expect(groundIn(EXAMPLE_DOWN)).toBeNull();
    expect(downOf(EXAMPLE_DOWN.approach)).not.toBeNull();
    for (const e of [EXAMPLE_AHEAD, EXAMPLE_PULL]) {
      const { hits, step, ground, ship } = e.ahead!;
      expect(groundIn(e)).toBe(hits);
      // It is marked where the way meets the ground, not in the air.
      const i = hits! / step;
      expect(ship[i]).toBeLessThanOrEqual(ground[i]);
      expect(ship[i - 1]).toBeGreaterThan(ground[i - 1]);
    }
  });
});
