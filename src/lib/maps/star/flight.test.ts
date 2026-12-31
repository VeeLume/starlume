import { describe, expect, it } from "vitest";
import { aroundBody, facing, turner, type View } from "./camera";
import { atlas, node } from "./fixture";
import { between, clock, clocks, far, flightIn, onGround, stepped, trailOf, turn, waysOf, type Flight } from "./flight";
import { sceneOf } from "./scene";
import { len, sub, type Vec } from "./vec";

const one = atlas.systems.get("One")!;
const rock = node("Rock");
const R = rock.radius * 1000;
const spot = (id: string) => node(id).off!.map((x) => x * 1e9) as Vec;

/** Rock as a globe, seen from over this spot. */
function drawn(over: Vec, flight: Partial<Flight>) {
  const view: View = { ...aroundBody(one, rock, { w: 800, h: 600 }, true), ...facing(over) };
  const scene = sceneOf({
    ...{ atlas, system: one, view, w: 800, h: 600, middle: [400, 300], sel: "Rock", kind: "", keep: null, marks: new Map(), legs: [], blocked: [], edge: [30, 30, 770, 570] },
  });
  expect(scene.globe?.id).toBe("Rock");
  return flightIn(view, scene.project, rock, { here: null, track: [], target: null, past: [], ...flight });
}

describe("over the ground", () => {
  it("goes along the ground, not through it", () => {
    const [a, b] = [[R, 0, 0] as Vec, [0, R, 0] as Vec];
    const half = between(a, b, 0.5);
    expect(len(half)).toBeCloseTo(R, 3);
    expect(half[0]).toBeCloseTo(half[1], 3);
    expect(len(sub(between(a, b, 0), a))).toBeLessThan(0.001);
    expect(len(sub(between(a, a, 0.3), a))).toBeLessThan(0.001);
  });
  it("steps in a compass direction", () => {
    const north = stepped([R, 0, 0], 0, 1000);
    expect(north[2]).toBeCloseTo(1000, 1);
    const east = stepped([R, 0, 0], 90, 1000);
    expect([east[1], len(east)]).toEqual([expect.closeTo(1000, 1), expect.closeTo(R, 3)]);
  });
});

describe("your ship in the picture", () => {
  const [mine, town] = [spot("Mine"), spot("Town")];
  const here = { at: mine, heading: 0, sure: 40_000 };

  it("is where its place is, with its nose to the north", () => {
    const d = drawn(mine, { here });
    expect(Math.hypot(d.ship!.x - 400, d.ship!.y - 300)).toBeLessThan(120);
    const up = turner(facing(mine))([0, 0, 1]);
    expect(Math.sign(-Math.sin(d.ship!.nose!))).toBe(Math.sign(up[1]));
    expect(d.ring).toHaveLength(48);
    expect(d.way).toEqual([]);
  });
  it("has a way to its target, and one that was flown", () => {
    const track = [0, 0.2, 0.4].map((u) => between(town, mine, u));
    const d = drawn(mine, { here, target: town, track, past: [track] });
    expect(d.way.length).toBeGreaterThan(40);
    expect([d.way[0][0], d.way[0][1]]).toEqual([d.ship!.x, d.ship!.y]);
    expect([d.track.length, d.past.length]).toEqual([3, 2]);
  });
  it("is not drawn through the globe", () => {
    const d = drawn(mine.map((x) => -x) as Vec, { here, target: mine, track: [mine, mine] });
    expect([d.ship, d.target, d.track, d.ring]).toEqual([null, null, [], []]);
  });
});

describe("where you have been", () => {
  const stays = (...ids: string[]) => ids.map((place, i) => ({ place, at: i }));
  const ids = (sessions: { place: string; at: number }[][]) => trailOf(atlas, sessions).map((s) => s.map((x) => x.node.id));

  it("leaves out the moon or planet around a place that is on it already", () => {
    expect(ids([stays("Farm", "Rock", "Gate", "Ice", "Stop")])).toEqual([["Farm", "Gate", "Ice", "Stop"]]);
    expect(ids([stays("Farm", "Rock", "Farm")])).toEqual([["Farm"]]);
  });
  it("skips what the map does not know", () => {
    expect(ids([stays("gone"), stays("Stop", "gone", "Farm")])).toEqual([["Stop", "Farm"]]);
  });
  it("counts a way there and back as one, and how long ago it was", () => {
    const at = (id: string, at: number) => ({ node: node(id), at });
    const ways = waysOf([[at("Gate", 1), at("Ice", 2), at("Gate", 3)], [at("Gate", 9), at("Stop", 10)], [at("Farm", 6), at("Gate", 6.5)]], (a, b) => [[a, b]]);
    expect(ways.map((w) => [w.a.id, w.b.id, w.times, w.ago])).toEqual([["Ice", "Gate", 2, 1], ["Gate", "Stop", 1, 0], ["Farm", "Gate", 1, 0.5]]); // prettier-ignore
    expect(waysOf([], () => [])).toEqual([]);
  });
  it("draws them, and glows where you were", () => {
    const view = { ...aroundBody(one, rock, { w: 800, h: 600 }, false), s: 8, c: [0, 0, 0] as Vec };
    const wish = { atlas, system: one, view, w: 800, h: 600, middle: [400, 300] as [number, number], sel: "", kind: "" as const, keep: null, marks: new Map(), legs: [], blocked: [], edge: [30, 30, 770, 570] as [number, number, number, number] };
    const [gate, ice] = [node("Gate"), node("Ice")];
    const s = sceneOf({ ...wish, went: [{ a: gate, b: ice, times: 4, ago: 0.5 }], been: new Map([["Gate", 4], ["Farm", 1], ["Town", 3]]) }); // prettier-ignore
    expect(s.trail).toMatchObject([{ times: 4, ago: 0.5 }]);
    const dot = s.dots.find((q) => q.node.id === "Gate")!;
    expect(s.haunts).toContainEqual({ x: dot.x, y: dot.y, r: 21 });
    expect(s.haunts).toHaveLength(2);
  });
});

describe("in words", () => {
  it("says how far, how long and which way", () => {
    expect([far(42), far(640), far(12_340), far(250_000)]).toEqual(["40 m", "640 m", "12.3 km", "250 km"]);
    expect([clock(8), clock(95), clock(3725)]).toEqual(["0:08", "1:35", "1:02:05"]);
    expect([clocks([95, 95.2]), clocks([134, 153])]).toEqual(["1:35", "2:14 to 2:33"]);
    expect([turn(0.4), turn(-32.2), turn(178)]).toEqual(["Straight on", "32° left", "178° right"]);
  });
  it("flies over the ground to outposts and cities only", () => {
    expect(["Farm", "Town", "Harbor", "Stop", "Rock"].map((id) => onGround(node(id)))).toEqual([true, true, false, false, false]);
  });
});
