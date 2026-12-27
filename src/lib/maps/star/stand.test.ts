import { describe, expect, it } from "vitest";
import { atlas, node } from "./fixture";
import { EYE, aroundBody, axesOf, facing, seenFrom, type View } from "./camera";
import { groundAt, inPlace, into, landOf, onBody, outOf, type Land } from "./land";
import { standsOn } from "./nav";
import { above, axesAt, ballUnder, closeness, compass, groundUnder, heldBy, inHand, lean, leastPitch, movedBy, nearer, onTheWay, risen, seenIn, stood, turnedBy, viewOf, type Stand } from "./stand";
import { RAD, add, dot, len, sub, unit, type Vec } from "./vec";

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
  it("does not turn by zooming, wherever one goes down", () => {
    for (const spot of [at, ballUnder(globe, body, 180, -90)!, ballUnder(globe, body, -120, 160)!]) {
      let d = stood(globe, null, body, spot);
      const was = axesAt(d);
      while (EYE / d.s > 300) {
        d = nearer(d, d.s * 1.05, sub(add(spot, compass(spot)[0], 50), d.at));
        // The spot one is held by comes along.
        if (lean(d) === 1) d = heldBy(d, null, add([0, 0, 0], unit(add(d.at, d.c)), len(at)));
        for (const [i, a] of axesAt(d).entries()) expect(dot(a, was[i])).toBeCloseTo(1, 4);
      }
      expect(lean(d)).toBe(1);
    }
  });
  it("comes back to the globe as it was, a little with every step", () => {
    let d = turnedBy(inHand({ ...down, c: [0, 0, 0], s: EYE / 3000 }, null), 200, -220, 4);
    let was = axesAt(d);
    let most = 0;
    while (EYE / d.s < 6_000_000) {
      d = nearer(d, d.s / 1.05, [0, 0, 0]);
      const now = axesAt(d);
      most = Math.max(most, ...now.map((a, i) => Math.acos(Math.min(1, dot(a, was[i]))) / RAD));
      was = now;
    }
    expect(most).toBeLessThan(7);
    for (const [i, a] of axesOf(globe).entries()) expect(dot(a, was[i])).toBeCloseTo(1, 6);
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
    expect(inHand(d, null)).toBe(d);
    expect(lean(d)).toBe(1);
  });
  it("is taken in hand halfway to the globe without a jump, and turns evenly", () => {
    for (const far of [600_000, 118_000, 40_000, 12_000]) {
      // Zoomed in on beside the middle: it is seen from a slant.
      const spot = ballUnder(globe, body, 180, -90)!;
      let d = stood(globe, null, body, spot);
      d = nearer(d, EYE / far, [0, 0, 0]);
      const held = inHand(d, null);
      const p = add(spot, compass(spot)[0], far / 20);
      const [a, b] = [seenIn(d, sub(p, d.at))!, seenIn(held, sub(p, held.at))!];
      expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeLessThan(0.01);
      expect(lean(held)).toBe(1);
      // What is in the middle stays there, and every pixel does as much.
      const way = (dx: number, dy: number) => axesAt(turnedBy(held, dx, dy, 4));
      let last = way(0, 0);
      for (let i = 1; i <= 200; i++) {
        const next = way(i * 2, -i);
        const by = Math.acos(Math.min(1, dot(next[2], last[2]))) / RAD;
        expect(by).toBeLessThan(1);
        last = next;
      }
      const done = turnedBy(held, 400, -200, 4);
      expect(seenIn(done, held.c)).toMatchObject({ x: expect.closeTo(0, 3), y: expect.closeTo(0, 3) });
      // The horizon is level then.
      expect(dot(axesAt(done)[0], unit(done.at))).toBeCloseTo(0, 6);
      // Farther off it is the globe again as it was.
      expect(lean({ ...done, s: EYE / 9_000_000 })).toBe(0);
    }
  });
  it("never sees the ground from below", () => {
    const land = landOf(packed())!;
    const [, , up] = compass(land.at);
    for (const yaw of [0, 90, 200]) {
      const under: Stand = { ...down, at: land.at, c: add([0, 0, 0], up, -900), s: EYE / 400, yaw, pitch: 4 };
      const d = above(under, land);
      const eye = add(add(d.at, d.c), axesAt(d)[2], -EYE / d.s);
      const q = into(land, eye, [0, 0, 0]);
      expect(q[2]).toBeGreaterThan(groundAt(land, q[0], q[1])[2]);
      expect(len(sub(above(d, land).c, d.c))).toBeLessThan(1);
    }
  });
  it("turns about the ground, not a point above or below it", () => {
    const land = landOf(packed())!;
    const [, , up] = compass(land.at);
    const d: Stand = { ...down, node: null, at: land.at, c: add([0, 0, 0], up, 300), s: EYE / 2000, yaw: 30, pitch: 40 };
    const held = inHand(d, land);
    const q = into(land, add(held.at, held.c), [0, 0, 0]);
    expect(Math.abs(q[2] - groundAt(land, q[0], q[1])[2])).toBeLessThan(25);
    const p = add(land.at, [400, 200, 100]);
    const [a, b] = [seenIn(d, sub(p, d.at))!, seenIn(held, sub(p, held.at))!];
    expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeLessThan(4);
  });
  it("rises over a hill slowly as one turns to it", () => {
    const land = landOf(packed())!;
    let last: number | null = null;
    for (let yaw = 0; yaw <= 360; yaw += 1) {
      const least = leastPitch({ ...down, at: land.at, c: [0, 0, 0], s: EYE / 2000, yaw }, land);
      if (last !== null) expect(Math.abs(least - last)).toBeLessThan(3);
      last = least;
    }
  });
  it("moves over the ground, which stays as high", () => {
    let d: Stand = { ...down, s: EYE / 2000, c: [0, 0, 0], yaw: 0, pitch: 28, slip: 0 };
    const p = seenIn(movedBy(d, 60, 0, null), [0, 0, 0])!;
    expect([p.x, p.y]).toEqual([expect.closeTo(60, 1), expect.closeTo(0, 1)]);
    // Pulled down, one gets ahead: north here.
    expect(dot(movedBy(d, 0, 100, null).c, compass(at)[1])).toBeGreaterThan(70);
    for (let i = 0; i < 400; i++) d = heldBy(movedBy(d, 0, 400, null), null, add(d.at, movedBy(d, 0, 400, null).c), true);
    expect(d.pitch).toBe(28);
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
