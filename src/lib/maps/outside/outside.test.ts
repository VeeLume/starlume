import { describe, expect, it } from "vitest";
import type { MapSiteView, OutsideSpot } from "$lib/bindings";
import type { Frame } from "$lib/maps/star/land";
import type { Vec } from "$lib/maps/star/vec";
import { axes, between, closer, holeIn, marksOf, named, near, nearest, outsideOf, project, rowsOf, shifted, whole, type Hole, type Orbit } from "./model";

const free = { w: 900, h: 700 };
const place = { middle: [100, -50, 20] as [number, number, number], radius: 1000 };
const spot = (kind: OutsideSpot["kind"], size: OutsideSpot["size"] = null, map: string | null = null): OutsideSpot => ({ kind, size, map, at: [0, 0, 0] });
const site: MapSiteView = { id: "cru-l1", name: "CRU-L1", part: "Concourse", group: "", system: "Stanton", near: "" };

describe("the shapes", () => {
  it("come out of the bytes where the list says", () => {
    const data = new ArrayBuffer(6 * 4 + 3 * 48 + 7 * 6);
    new Uint32Array(data, 0, 6).set([0, 1, 2, 2, 1, 0]);
    new Float32Array(data, 24, 36).set([...Array(36).keys()]);
    new Uint16Array(data, 24 + 144, 21).set([...Array(21).keys()]);
    const box = { low: [0, 0, 0] as [number, number, number], size: [1, 1, 1] as [number, number, number] };
    const o = outsideOf({ ...place, stands: null, holes: [], spots: [], shapes: [{ indices: [0, 3], parts: [0, 1], corners: [0, 3], ...box }, { indices: [3, 3], parts: [1, 2], corners: [3, 4], ...box }] }, data);
    expect([...o.shapes[1].indices]).toEqual([2, 1, 0]);
    expect(o.shapes[1].parts.length).toBe(24);
    expect(o.shapes[1].parts[0]).toBe(12);
    expect([...o.shapes[1].corners]).toEqual([...Array(12).keys()].map((i) => i + 9));
  });
  it("have their holes where the ground beside them does", () => {
    // Two frames on a body, one turned a quarter about z and 100 m along x.
    const land: Frame = { at: [0, 0, 5000], axes: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] }; // prettier-ignore
    const stands: Frame = { at: [100, 0, 5010], axes: [[0, 1, 0], [-1, 0, 0], [0, 0, 1]] }; // prettier-ignore
    // 10 by 4 by 2 m each way, 30 m along the place's own x.
    const hole: Hole = [[0.1, 0, 0, -3], [0, 0.25, 0, 0], [0, 0, 0.5, 0]]; // prettier-ignore
    const there = holeIn(land, stands, hole);
    const at = (p: Vec) => there.map((r) => r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
    expect(at([100, 30, 10]).map((x) => x + 0)).toEqual([0, 0, 0]);
    expect(at([96, 40, 12])).toEqual([1, 1, 1]);
  });
});

describe("the marks", () => {
  const marks = marksOf([spot("pad", "small"), spot("hangar", "xl"), spot("hangar", "small"), spot("hangar", "xl"), spot("docking"), spot("inside", null, "cru-l1"), spot("inside", null, "gone")], [site]);
  it("leave out a floor plan the app does not have", () => {
    expect(marks.filter((m) => m.kind === "inside").map((m) => m.name)).toEqual(["Concourse"]);
  });
  it("are listed by kind, the largest first", () => {
    expect(rowsOf(marks).map((r) => `${r.n} ${r.name}`)).toEqual(["2 Extra large hangars", "1 Small hangar", "1 Small landing pad", "1 Docking port"]);
  });
  it("say their name only where there is room", () => {
    const at = (id: string, x: number, rank: number) => ({ id, x, y: 0, w: 60, rank });
    expect(named([at("a", 0, 1), at("b", 40, 0), at("c", 400, 2)])).toEqual(new Set(["b", "c"]));
  });
});

describe("the camera", () => {
  const start = whole(place, free);
  it("starts with all of it in the picture", () => {
    expect(project(start, free.h, place.middle)).toMatchObject({ x: 0, y: -0 });
    const [right, up] = axes(start);
    for (const a of [right, up]) {
      const p = project(start, free.h, place.middle.map((x, i) => x + a[i] * place.radius * 0.8) as [number, number, number])!;
      expect(Math.abs(p.x) < free.w / 2 && Math.abs(p.y) < free.h / 2).toBe(true);
    }
  });
  it("keeps what the cursor is at in its place", () => {
    const aim: [number, number, number] = [400, 300, 60];
    const was = project(start, free.h, aim)!;
    const now = project(closer(start, 1.3, aim, [50, 1e6]), free.h, aim)!;
    expect(now.x).toBeCloseTo(was.x, 4);
    expect(now.y).toBeCloseTo(was.y, 4);
  });
  it("drags the place along with the cursor, not out of the picture", () => {
    const p = project(shifted(start, 40, -25, free.h, place), free.h, place.middle)!;
    expect(p.x).toBeCloseTo(40);
    expect(p.y).toBeCloseTo(-25);
    const far = shifted(start, 1e6, 0, free.h, place);
    expect(Math.hypot(...far.c.map((x, i) => x - place.middle[i]))).toBeCloseTo(place.radius);
  });
  it("comes close to a shelter", () => {
    const shelter = { ...place, radius: 50 };
    const all = whole(shelter, free);
    expect(nearest(shelter)).toBeLessThan(all.d / 4);
    expect(near(all, [100, -20, 20], shelter).d).toBeLessThan(all.d);
  });
  it("turns the short way", () => {
    const a: Orbit = { ...start, yaw: 350 };
    expect(between(a, { ...start, yaw: 10 }, 0.5).yaw).toBeCloseTo(360);
  });
  it("goes to a mark on the side it lies on", () => {
    const to = near(start, [100, 850, 20], place);
    expect(axes(to)[2][1]).toBeGreaterThan(0.8);
    expect(to.d).toBeLessThan(start.d);
  });
});
