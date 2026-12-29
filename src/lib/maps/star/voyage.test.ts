import { describe, expect, it } from "vitest";
import type { CourseView, InSpace } from "$lib/bindings";
import { axesOf, framing, towards, wholeSystem } from "./camera";
import { atlas, node } from "./fixture";
import { home } from "./nav";
import { sceneOf } from "./scene";
import { dot, len, sub, type Vec } from "./vec";
import { followAt, onLeg, sameAt, strays, voyageIn, voyageOf } from "./voyage";

const nowhere: InSpace = { system: null, place: null, at: null, jump: null, fuel: null, range: null };
const jump = (left: number): InSpace["jump"] => ({ from: "Rock", to: "Ice", short: false, goal: null, start: [10, 0, 0], end: [0, 40, 0], all: 41.2, left, arrival: 60 });
const one = atlas.systems.get("One")!;
const SIZE = { w: 800, h: 600 };

describe("where your ship is", () => {
  it("goes by the telemetry, else by the Session Log", () => {
    expect(voyageOf(atlas, { ...nowhere, system: "One", place: "Rock", at: [10, 0, 0] }, node("Den"))?.node).toBe(node("Rock"));
    expect(voyageOf(atlas, nowhere, node("Den"))).toMatchObject({ system: "Two", node: { id: "Den" } });
    expect(voyageOf(atlas, null, null)).toBeNull();
  });
  it("is at no place where a jump was broken off", () => {
    const v = voyageOf(atlas, { ...nowhere, system: "One", at: [5, 20, 0] }, node("Rock"));
    expect([v?.node, v?.pos]).toEqual([null, [5, 20, 0]]);
  });
  it("is on the line of its jump, as far from its end as is left", () => {
    const v = voyageOf(atlas, { ...nowhere, system: "One", place: "Rock", at: [10, 0, 0], jump: jump(10) }, null)!;
    const at = onLeg(v.jump!)!;
    expect(len(sub(at, [0, 40, 0]))).toBeCloseTo(10);
    expect(at[0] / 10 + at[1] / 40).toBeCloseTo(1);
    expect(v.node).toBeNull();
    expect(onLeg({ ...v.jump!, end: null })).toBeNull();
  });
  it("knows where the whole way goes, past a stop", () => {
    const on = (more: object) => voyageOf(atlas, { ...nowhere, system: "One", place: "Rock", at: [10, 0, 0], jump: { ...jump(10)!, ...more } }, null)!.jump!;
    expect([on({}).to?.id, on({}).goal?.id]).toEqual(["Ice", "Ice"]);
    expect([on({ goal: "Harbor" }).to?.id, on({ goal: "Harbor" }).goal?.id]).toEqual(["Ice", "Harbor"]);
    expect([on({ to: null, goal: "Harbor" }).to, on({ to: null, goal: "Harbor" }).goal?.id]).toEqual([null, "Harbor"]);
  });
  it("is there already on the hop from a Lagrange point to its station", () => {
    const v = voyageOf(atlas, { ...nowhere, system: "One", place: "Harbor", at: [10, 0, 0], jump: { ...jump(0.015)!, from: "Harbor", to: "Harbor" } }, null)!;
    expect([v.jump, v.node?.id]).toEqual([null, "Harbor"]);
  });
});

describe("the course that is set", () => {
  const at = (space: Partial<InSpace>, set: CourseView) => voyageOf(atlas, { ...nowhere, system: "One", place: "Rock", at: [10, 0, 0], ...space }, null, set)!.course;
  const trip = { far: 41.2, quickest: 200, slowest: 200 };
  it("says how far and how long, also where nobody knows the place", () => {
    expect(at({}, { to: "Ice", trip })).toMatchObject({ to: { id: "Ice" }, all: 41.2, takes: [200, 200] });
    expect(at({}, { to: null, trip: { far: null, quickest: 180, slowest: 200 } })).toEqual({ to: null, all: null, takes: [180, 200] });
  });
  it("has no time while the drive is not known, and is nothing around the planet", () => {
    expect(at({}, { to: "Ice", trip: null })).toMatchObject({ takes: null });
    expect(at({}, { to: "Ice", trip: null })?.all).toBeCloseTo(41.23, 1);
    expect(at({}, { to: "Rock", trip: null })).toBeNull();
    expect(at({}, { to: null, trip: null })).toBeNull();
  });
  it("is the jump's once that begins", () => {
    expect(at({ jump: jump(10) }, { to: "Ice", trip })).toBeNull();
  });
});

describe("following it", () => {
  const at = (space: Partial<InSpace>) => voyageOf(atlas, { ...nowhere, system: "One", ...space }, null)!;
  it("shows what it is at, and the system while it jumps", () => {
    expect(followAt(at({ place: "Harbor" }), null)).toEqual({ ...home("One"), sel: "Harbor" });
    expect(followAt(at({ place: "Farm" }), null)).toMatchObject({ sel: "Farm", globe: true });
    expect(followAt(at({ place: "Harbor" }), node("Pebble"))).toMatchObject({ sel: "Pebble", globe: true });
    expect(followAt(at({ place: "Gate" }), null)).toEqual(home("One"));
    expect(followAt(at({ place: "Harbor", jump: jump(10) }), null)).toEqual(home("One"));
  });
  it("goes on while one looks at a place of the same planet", () => {
    const led = { ...home("One"), sel: "Harbor" };
    expect(sameAt(led, { ...led })).toBe(true);
    expect(strays(atlas, led, { ...home("One"), sel: "Rock" })).toBe(false);
    expect(strays(atlas, led, { ...home("One"), sel: "Ice" })).toBe(true);
    expect(strays(atlas, led, home("One"))).toBe(true);
    expect(strays(atlas, led, home("Two"))).toBe(true);
  });
  it("has the ship and where it goes in the picture, closer and closer", () => {
    const open = wholeSystem(one, SIZE);
    const to: Vec = [0, 40, 0];
    let was = 0;
    for (const ship of [[10, 0, 0], [5, 20, 0], [1, 36, 0]] as Vec[]) {
      const v = framing(open, [ship, to], SIZE, 500);
      const [right, up] = axesOf(v);
      for (const p of [ship, to]) {
        expect(Math.abs(dot(sub(p, v.c), right) * v.s)).toBeLessThan(SIZE.w / 2);
        expect(Math.abs(dot(sub(p, v.c), up) * v.s)).toBeLessThan(SIZE.h / 2);
      }
      expect(v.s).toBeGreaterThan(was);
      was = v.s;
    }
    expect(framing(open, [to, to], SIZE, 500).s).toBe(500);
  });
  it("comes nearer with every step and gets there", () => {
    const [a, b] = [wholeSystem(one, SIZE), { c: [0, 40, 0] as Vec, s: 300, yaw: 170, pitch: 60 }];
    const half = towards(a, b, 0.5);
    expect(half.s).toBeCloseTo(Math.sqrt(a.s * b.s));
    expect(towards(a, b, 1)).toEqual({ ...b, yaw: expect.closeTo(-190) });
  });
});

describe("your ship in the picture", () => {
  const view = wholeSystem(one, SIZE);
  const scene = sceneOf({ atlas, system: one, view, ...SIZE, middle: [400, 300], sel: "", kind: "", keep: null, marks: new Map(), legs: [], blocked: [], edge: [30, 30, 770, 570] });
  const seen = (id: string) => scene.dots.find((d) => d.node.id === id)!;
  const drawn = (space: Partial<InSpace>, at: Vec | null) => voyageIn(scene, voyageOf(atlas, { ...nowhere, system: "One", ...space }, null)!, at);

  it("is beside the place, or the planet that stands for it", () => {
    const rock = seen("Rock");
    for (const place of ["Rock", "Harbor", "Farm"]) {
      const d = drawn({ place, at: node(place).pos }, null)!;
      expect(Math.hypot(d.ship!.x - rock.x, d.ship!.y - rock.y)).toBeLessThan(rock.r + 45);
      expect(d.ahead).toBeNull();
    }
  });
  it("points where it goes, and stops short of the planet", () => {
    const d = drawn({ place: "Rock", jump: jump(20) }, [5, 20, 0])!;
    const ice = seen("Ice");
    expect(Math.cos(d.ship!.nose) * (ice.x - d.ship!.x) + Math.sin(d.ship!.nose) * (ice.y - d.ship!.y)).toBeGreaterThan(0);
    const end = drawn({ place: "Rock", jump: jump(0) }, [0, 40, 0])!;
    expect(Math.hypot(end.ship!.x - ice.x, end.ship!.y - ice.y)).toBeCloseTo(ice.r + 22);
  });
  it("shows only where it goes while nobody knows where it began", () => {
    const d = drawn({ jump: { ...jump(20)!, start: null } }, null)!;
    expect([d.ship, d.ahead]).toEqual([null, null]);
    expect(d.goal).toMatchObject({ x: seen("Ice").x, y: seen("Ice").y });
  });
  it("has no name written over it", () => {
    for (const id of ["Gate", "Rock"]) {
      const s = sceneOf({ atlas, system: one, view, ...SIZE, middle: [400, 300], sel: "", kind: "", keep: null, marks: new Map(), legs: [], blocked: [], edge: [30, 30, 770, 570], sides: new Map([[id, "b"]]), ship: node(id) });
      expect(s.labels.find((l) => l.id === id)!.side).not.toBe("b");
    }
  });
  it("has no name written over its way", () => {
    const [from, to]: [Vec, Vec] = [[10, 0, 0], [0, 40, 0]];
    const wish = { atlas, system: one, view, ...SIZE, middle: [400, 300] as [number, number], sel: "", kind: "" as const, keep: null, marks: new Map(), legs: [], blocked: [], edge: [30, 30, 770, 570] as [number, number, number, number] };
    for (const id of ["Rock", "Ice"]) {
      const { side } = sceneOf({ ...wish, course: [from, to] }).labels.find((l) => l.id === id)!;
      const [a, b] = [from, to].map((p) => scene.project(p));
      const way = id === "Rock" ? [b.x - a.x, b.y - a.y] : [a.x - b.x, a.y - b.y];
      const off = { l: [-1, 0], r: [1, 0], t: [0, -1], b: [0, 1] }[side!];
      expect((off[0] * way[0] + off[1] * way[1]) / Math.hypot(way[0], way[1])).toBeLessThan(0.95);
    }
  });
  it("is not in another system's picture", () => {
    expect(voyageIn(scene, voyageOf(atlas, nowhere, node("Den"))!, null)).toBeNull();
  });
});
