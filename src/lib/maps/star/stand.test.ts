import { describe, expect, it } from "vitest";
import { atlas, node } from "./fixture";
import { EYE, aroundBody, axesOf, facing, seenFrom, type View } from "./camera";
import { groundAt, inPlace, into, landOf, onBody, outOf, type Land } from "./land";
import { standsOn } from "./nav";
import { axesAt, ballUnder, closeness, compass, groundUnder, heldBy, lean, leastPitch, movedBy, nearer, onTheWay, risen, seenIn, stood, turnedBy, viewOf, type Stand } from "./stand";
import { add, dot, len, sub, unit, type Vec } from "./vec";

const size = { w: 1100, h: 900 };
/** A body of 1000 km with a place at 40 degrees north. */
const body = { ...node("Rock"), radius: 1000 };
const at: Vec = [600_000, 480_000, 640_312];
const place = { ...node("Rock"), id: "camp" };
const globe: View = { ...aroundBody(atlas.systems.get("One")!, body, size, true), ...facing(at) };
const down = stood(globe, place, body, at);

/** Where a point on the body (m from the place) is in a view, px. */
function inView(v: View, p: Vec): [number, number] {
  const q = seenFrom(v)(add(body.pos, add(at, p), 1e-9));
  const k = EYE / (EYE + q[2]);
  return [q[0] * k, q[1] * k];
}
const POINTS: Vec[] = [[0, 0, 0], [80_000, -20_000, 0], [-30_000, 60_000, -20_000]]; // prettier-ignore

describe("down at a place", () => {
  it("takes the globe's picture over and hands it back without a jump", () => {
    const back = risen(down);
    for (const p of POINTS) {
      const was = inView(globe, p);
      for (const v of [viewOf(down), back]) {
        const now = inView(v, p);
        expect(now[0]).toBeCloseTo(was[0], 3);
        expect(now[1]).toBeCloseTo(was[1], 3);
      }
    }
    expect(back.s / globe.s).toBeCloseTo(1, 9);
    expect([back.yaw, back.pitch]).toEqual([globe.yaw, globe.pitch]);
  });
  it("says how close one is when the globe is that large", () => {
    const s = closeness(down, globe.s, 1.5);
    expect(risen({ ...down, c: [0, 0, 0], s }).s / globe.s).toBeCloseTo(1.5, 6);
  });
  it("is one way down: small steps of the zoom are small steps of the picture", () => {
    let d = down;
    let was = axesAt(d);
    let most = 0;
    while (EYE / d.s > 300) {
      d = nearer(d, d.s * 1.05, [0, 0, 0]);
      const now = axesAt(d);
      most = Math.max(most, ...now.map((a, i) => (Math.acos(Math.min(1, dot(a, was[i]))) * 180) / Math.PI));
      was = now;
    }
    expect(most).toBeLessThan(2);
    // And at the end one looks from the side, the horizon level.
    const [east, north, up] = compass(at);
    expect((Math.asin(-dot(was[2], up)) * 180) / Math.PI).toBeCloseTo(28, 5);
    expect(dot(was[0], up)).toBeCloseTo(0, 6);
    // North is still about up, as on the globe.
    expect(dot(was[2], north)).toBeGreaterThan(Math.abs(dot(was[2], east)));
  });
  it("comes back up the same way", () => {
    let d = down;
    for (let i = 0; i < 40; i++) d = nearer(d, d.s * 1.2, [0, 0, 0]);
    for (let i = 0; i < 40; i++) d = nearer(d, d.s / 1.2, [0, 0, 0]);
    expect(d.s / down.s).toBeCloseTo(1, 6);
    expect(risen(d).yaw).toBe(globe.yaw);
  });
  it("keeps what the cursor is at in its place, also while it leans over", () => {
    let d: Stand = { ...down, c: [0, 0, 0], s: EYE / 40_000 };
    const aim: Vec = add([0, 0, 0], compass(at)[0], 3000);
    const was = seenIn(d, aim)!;
    for (let i = 0; i < 30; i++) d = nearer(d, d.s * 1.08, aim);
    const now = seenIn(d, aim)!;
    expect([now.x, now.y]).toEqual([expect.closeTo(was.x, 4), expect.closeTo(was.y, 4)]);
  });
  it("shows the same as the map's own camera", () => {
    const d: Stand = { ...down, s: EYE / 9000, c: [200, 100, -50], yaw: 70, pitch: 35 };
    const v = viewOf(d);
    for (const [i, a] of axesOf(v).entries()) expect(dot(a, axesAt(d)[i])).toBeCloseTo(1, 9);
    const p: Vec = [900, -400, 300];
    const q = seenIn(d, p)!;
    const [x, y] = inView(v, p);
    expect(x).toBeCloseTo(q.x, 1);
    expect(y).toBeCloseTo(q.y, 1);
  });
  it("finds the ground under the cursor, and none in the sky", () => {
    const d: Stand = { ...down, s: EYE / 2000, c: [0, 0, 0], yaw: 0, pitch: 28 };
    const p = groundUnder(d, null, 200, -100)!;
    expect(dot(p, unit(at))).toBeCloseTo(0, 3);
    const q = seenIn(d, p)!;
    expect([q.x, q.y]).toEqual([expect.closeTo(200, 3), expect.closeTo(-100, 3)]);
    expect(groundUnder({ ...d, pitch: 5 }, null, 0, 900)).toBeNull();
  });
  it("turns close by about the place", () => {
    const d: Stand = { ...down, s: EYE / 2000, c: [0, 0, 0], yaw: 10, pitch: 28 };
    const to = turnedBy(d, 100, -200, 4);
    expect([to.yaw, to.pitch, to.from]).toEqual([40, 4, d.from]);
    expect(lean(d)).toBe(1);
  });
  it("moves over the ground, which stays as high", () => {
    let d: Stand = { ...down, s: EYE / 2000, c: [0, 0, 0], yaw: 0, pitch: 28 };
    const p = seenIn(movedBy(d, 60, 0, null), [0, 0, 0])!;
    expect([p.x, p.y]).toEqual([expect.closeTo(60, 1), expect.closeTo(0, 1)]);
    // Pulled down, one gets ahead: north here.
    expect(dot(movedBy(d, 0, 100, null).c, compass(at)[1])).toBeGreaterThan(70);
    for (let i = 0; i < 400; i++) d = heldBy(movedBy(d, 0, 400, null), null, add(d.at, movedBy(d, 0, 400, null).c));
    expect(len(d.at)).toBeCloseTo(len(at), 3);
    expect(d.at[2]).toBeGreaterThan(at[2] + 50_000);
  });
  it("is the same picture held by another spot, but for how the body bends", () => {
    const d: Stand = { ...down, s: EYE / 2000, c: [0, 0, 0], yaw: 40, pitch: 28 };
    const spot = add(at, compass(at)[0], 900);
    const e = heldBy(d, null, spot);
    for (const p of [[0, 0, 0], [500, -300, 80]] as Vec[]) {
      const [a, b] = [seenIn(d, p)!, seenIn(e, sub(add(at, p), spot))!];
      expect(Math.hypot(b.x - a.x, b.y - a.y)).toBeLessThan(2);
    }
  });
  it("finds the spot of the globe the cursor is at", () => {
    const spot = ballUnder(globe, body, 120, -80)!;
    expect(len(spot)).toBeCloseTo(1_000_000, 0);
    const [x, y] = inView(globe, sub(spot, at));
    expect([x, y]).toEqual([expect.closeTo(120, 2), expect.closeTo(-80, 2)]);
    expect(ballUnder(globe, body, 900, 0)).toBeNull();
    // Taken over there, nothing moves either.
    const v = viewOf(stood(globe, null, body, spot));
    expect(inView(v, sub(spot, at))[0]).toBeCloseTo(120, 2);
  });
  it("goes from one look to another without passing beside", () => {
    const to: Stand = { ...down, s: EYE / 800, c: [50, 0, 0], yaw: 20, pitch: 28 };
    expect(onTheWay(down, to, 1)).toBe(to);
    const half = onTheWay(down, to, 0.5);
    expect(half.s).toBeGreaterThan(down.s);
    expect(half.s).toBeLessThan(to.s);
    // What it goes to stays in the picture all the way.
    for (const u of [0.2, 0.5, 0.8]) {
      const q = seenIn(onTheWay(down, to, u), to.c)!;
      expect(Math.hypot(q.x, q.y)).toBeLessThan(300);
    }
  });
});

/** Ground around the place that rises to the east by a tenth. */
function packed(side = 64, squares = 9, tinted = 2): ArrayBuffer {
  const data = new ArrayBuffer(128 + squares * 8 + squares * side * side * 2 + squares * tinted * tinted * 4);
  new Uint32Array(data, 0, 4).set([side, squares, tinted, 1]);
  const [east, north, up] = compass(at);
  const axes = [east, north, up];
  new Float64Array(data, 16, 14).set([...at, ...[0, 1, 2].flatMap((i) => axes.map((a) => a[i])), 1_000_000, 400_000]);
  const spans = new Float32Array(data, 128, squares * 2);
  const heights = new Uint16Array(data, 128 + squares * 8);
  for (let k = 0; k < squares; k++) {
    const reach = 400_000 / 2 ** k;
    spans.set([-reach / 10, reach / 10], k * 2);
    for (let i = 0; i < side * side; i++) heights[k * side * side + i] = Math.round((((i % side) + 0.5) / side) * 65535);
  }
  new Uint8Array(data, data.byteLength - 4).set([9, 8, 7, 200]);
  return data;
}
describe("the ground around a place", () => {
  const land = landOf(packed())!;
  it("is read out of the bytes Rust packs", () => {
    expect(landOf(new ArrayBuffer(0))).toBeNull();
    expect([land.side, land.spans.length, land.radius, land.reach]).toEqual([64, 9, 1_000_000, 400_000]);
    expect(land.at).toEqual(at);
    expect([land.tinted, land.frozen, land.tints.length]).toEqual([2, true, 9 * 16]);
    expect([...land.tints.slice(-4)]).toEqual([9, 8, 7, 200]);
    const from: Vec = [599_000, 481_000, 640_000];
    expect(len(sub(into(land, from, outOf(land, from, [30, -4, 12])), [30, -4, 12]))).toBeLessThan(1e-6);
    const p: Vec = [3, -4, 12];
    expect(len(sub(inPlace(land, onBody(land, p)), p))).toBeLessThan(1e-9);
    expect(dot(land.axes[2], unit(at))).toBeCloseTo(1, 9);
  });
  it("is as high as the finest square says, bent with the body", () => {
    for (const x of [-900, 150, 4000]) expect(groundAt(land, x, 20)[2]).toBeCloseTo(x / 10 - (x * x) / 2_000_000, 0);
  });
  it("is what the cursor is at", () => {
    const d: Stand = { ...down, s: EYE / 4000, c: [0, 0, 0], yaw: 30, pitch: 40 };
    const p = inPlace(land, groundUnder(d, land, 300, 50)!);
    expect(p[2]).toBeCloseTo(groundAt(land, p[0], p[1])[2], 0);
  });
  it("does not let a hill between the eye and the place", () => {
    const flat: Land = { ...land, spans: land.spans.map(() => [0, 0.001]) };
    const d: Stand = { ...down, s: EYE / 4000, c: [0, 0, 0], yaw: 270, pitch: 28 };
    // Looking west the eye is in the east, where the ground is higher.
    expect(leastPitch(d, land)).toBeGreaterThan(leastPitch(d, flat) + 3);
    expect(leastPitch({ ...d, yaw: 90 }, land)).toBe(4);
  });
});

describe("what stands on the ground", () => {
  const camp = { ...place, kind: "outpost", up: "rock", outpost: "camp" } as typeof place;
  const unread = () => undefined;
  const no = () => false;
  it("is an outpost, until one knows better", () => {
    expect(standsOn(camp, unread, no)).toBe(true);
    expect(standsOn(camp, () => null, no)).toBe(false);
    expect(standsOn(camp, unread, () => true)).toBe(false);
  });
  it("is no laser platform, and nothing in space", () => {
    expect(standsOn({ ...camp, outpost: "laser" }, unread, no)).toBe(false);
    expect(standsOn({ ...camp, up: null }, unread, no)).toBe(false);
    expect(standsOn({ ...camp, kind: "station" }, unread, no)).toBe(false);
  });
});
