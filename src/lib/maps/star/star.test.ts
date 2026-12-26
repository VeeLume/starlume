import { describe, expect, it } from "vitest";
import { gap, gm, nearestMarker, restName, shortName, way } from "./atlas";
import { aroundBody, hold, shift, under, wholeSystem } from "./camera";
import { atlas, node } from "./fixture";
import { flown, legsIn, type Mark, type Stop } from "./layers";
import { GROUP, SYSTEM, TRIP, beside, choose, focusOf, goal, groupOf, home, listOf, next, pickOnMap, upFrom } from "./nav";
import { detailOf, panelOf, search } from "./panel";
import { sceneOf, tagsOf, type Wish } from "./scene";

const one = atlas.systems.get("One")!;
const size = { w: 800, h: 600 };
const at = (sel: string, more = {}) => ({ ...home("One"), sel, ...more });

describe("the way between places", () => {
  it("is straight inside a system and goes through the gateways between them", () => {
    expect(gap(atlas, node("Rock"), node("Ice"))).toBeCloseTo(Math.hypot(10, 40));
    const over = way(atlas, node("Rock"), node("Den"))!;
    expect(over.stops.map((n) => n.id)).toEqual(["Rock", "Gate", "Back", "Den"]);
    expect(over.gm).toBeCloseTo(Math.hypot(40, 2) + 6);
  });
  it("draws only the legs of the system that is open", () => {
    const stops = [node("Rock"), null, node("Den")];
    expect(legsIn(atlas, "One", stops).map((l) => l.map((n) => n.id))).toEqual([["Rock", "Gate"]]);
    expect(legsIn(atlas, "Two", stops).map((l) => l.map((n) => n.id))).toEqual([["Back", "Den"]]);
  });
  it("measures a trip's legs where the plan does not, and counts its jumps", () => {
    const stop = (id: string, gm: number | null = null): Stop & { crosses: boolean } => ({ node: node(id), name: id, what: "", gm, crosses: false });
    const trip = flown(atlas, [stop("Rock"), stop("Ice", 7), stop("Den"), { ...stop("Den"), node: null }]);
    expect(trip.jumps).toBe(1);
    expect(trip.stops.map((s) => s.gm === null)).toEqual([true, false, false, true]);
    expect(trip.stops[1].gm).toBe(7);
  });
});

describe("names and numbers", () => {
  it("calls a rest stop by its Lagrange point, and keeps the rest", () => {
    expect([shortName(node("Stop")), restName(node("Stop"))]).toEqual(["ROK L4", "ROK-L4 Long Name"]);
    expect([shortName(node("Den")), restName(node("Den"))]).toEqual(["Den", ""]);
  });
  it("writes distances in the unit that reads well", () => {
    expect([gm(41.6), gm(1.94), gm(0.0514), gm(0.0004)]).toEqual(["42 Gm", "1.9 Gm", "51,000 km", "400 km"]);
  });
  it("finds the nearest marker", () => {
    expect([nearestMarker([0, 0, 5]), nearestMarker([0.2, -3, 1]), nearestMarker([4, 0, -1])]).toEqual(["OM-1", "OM-4", "OM-5"]);
  });
});

describe("the camera", () => {
  it("keeps a held spot under the cursor", () => {
    const view = wholeSystem(one, size);
    const spot = under(view, 120, -80);
    const moved = hold({ ...view, s: view.s * 2 }, spot, [120, -80], [0, 0, 0], 85);
    const now = under(moved, 120, -80);
    expect(now[0]).toBeCloseTo(spot[0]);
    expect(now[1]).toBeCloseTo(spot[1]);
  });
  it("moves a globe with the cursor, but not out of the picture", () => {
    const view = aroundBody(one, node("Rock"), size, true);
    const put = (v: typeof view) => sceneOf({ ...wish(at("Rock", { globe: true })), view: v }).dots.find((d) => d.node.id === "Rock")!;
    const [a, b] = [put(view), put(shift(view, 30, 20, node("Rock").pos, 1))];
    expect(b.x - a.x).toBeCloseTo(30, 0);
    expect(b.y - a.y).toBeCloseTo(20, 0);
    const far = shift(view, 1e6, 0, node("Rock").pos, 0.001);
    expect(Math.hypot(...far.c.map((v, i) => v - node("Rock").pos[i]))).toBeCloseTo(0.001);
  });
  it("stays as close as it was while places of one body are picked", () => {
    const from = at("Farm");
    const close = { ...goal(atlas, from, null, size), s: 1e6 };
    expect(next(atlas, from, at("Mine"), close, size).s).toBe(1e6);
    expect(next(atlas, from, at("Ice"), close, size).s).not.toBe(1e6);
  });
});

describe("places another page asked for", () => {
  const set = (...ids: string[]) => ({ ...home("One"), group: groupOf(ids.map(node), "Pistol") });

  it("stays at the body all of them are at, else shows the system", () => {
    const [ground, all] = [set("Farm", "Mine"), set("Farm", "Stop")];
    expect(focusOf(atlas, ground)).toEqual({ body: node("Rock"), globe: true });
    expect(focusOf(atlas, all)).toBeNull();
    expect(goal(atlas, all, null, size)).toEqual(wholeSystem(one, size));
    expect(upFrom(atlas, all)).toEqual(home("One"));
    expect(upFrom(atlas, ground)).toEqual(at("Rock", { globe: true }));
  });
  it("lists them under what they are for, the nearest first", () => {
    const wants = { atlas, trip: null, kind: "" as const, sites: [] };
    const near = panelOf({ ...wants, at: set("Farm", "Stop"), here: node("Stop") });
    expect([near.title, near.sub, near.figures[0].value]).toEqual(["Pistol", "In One", "2"]);
    expect(near.sections[0].rows.map((r) => [r.node.id, r.small])).toEqual([
      ["Stop", ""],
      ["Farm", "Rock"],
    ]);
    const unknown = panelOf({ ...wants, at: set("Mine", "Farm"), here: null });
    expect([unknown.sub, unknown.figures.length]).toEqual(["On Rock", 1]);
    expect(unknown.sections[0].rows.map((r) => r.node.id + r.value)).toEqual(["Farm", "Mine"]);
  });
  it("keeps the set while its places are looked through, and to one system", () => {
    const group = set("Farm", "Stop");
    expect(choose(atlas, group, node("Farm"), GROUP).group).toBe(group.group);
    expect(set("Farm", "Den").group?.nodes).toEqual([node("Farm")]);
    expect(groupOf([], "Pistol")).toBeNull();
  });
});

describe("moving around", () => {
  it("shows a planet among its moons, a moon and an outpost as a globe", () => {
    expect(focusOf(atlas, at("Rock"))).toEqual({ body: node("Rock"), globe: false });
    expect(focusOf(atlas, at("Pebble"))?.globe).toBe(true);
    expect(focusOf(atlas, at("Farm"))).toEqual({ body: node("Rock"), globe: true });
    expect(focusOf(atlas, at("Stop"))).toBeNull();
  });
  it("goes up one level at a time", () => {
    expect(upFrom(atlas, at("Rock", { globe: true }))).toEqual(at("Rock"));
    expect(upFrom(atlas, at("Pebble"))).toEqual(at("Rock"));
    expect(upFrom(atlas, at("Rock"))).toEqual(home("One"));
  });
  it("starts with the trip where there is one", () => {
    expect(listOf(atlas, home("One"), true)).toBe(TRIP);
    expect(listOf(atlas, home("One"), false)).toBe(SYSTEM);
    expect(listOf(atlas, at("Den", { list: TRIP }), true)).toBe(TRIP);
  });
  it("opens a row in its list and closes it again", () => {
    const open = choose(atlas, at("Rock", { globe: true }), node("Farm"), "Rock");
    expect(open).toMatchObject({ sel: "Farm", globe: true, list: "Rock" });
    expect(choose(atlas, open, node("Farm"), "Rock")).toMatchObject({ sel: "Rock", globe: true });
  });
  it("goes down to the surface when a picked planet is picked again", () => {
    expect(pickOnMap(atlas, at("Rock"), node("Rock"), false)).toEqual(at("Rock", { globe: true }));
    expect(pickOnMap(atlas, at("Pebble"), node("Pebble"), false)).toEqual(at("Pebble"));
  });
  it("hops through planets and through the moons of one", () => {
    expect(beside(one, node("Rock"))?.map((n) => n.id)).toEqual(["Ice", "Ice"]);
    expect(beside(one, node("Pebble"))).toBeNull();
  });
});

function wish(to: ReturnType<typeof at>, marks: [string, Mark[]][] = []): Wish {
  const view = goal(atlas, to, null, size);
  return { atlas, system: one, view, ...size, middle: [400, 300], sel: to.sel, kind: "", keep: null, marks: new Map(marks), legs: [], blocked: [] };
}

describe("the picture", () => {
  it("shows planets and gateways from far, and what is at a planet only up close", () => {
    const ids = (to: ReturnType<typeof at>) => sceneOf(wish(to)).dots.map((d) => d.node.id);
    expect(ids(home("One")).sort()).toEqual(["Gate", "Ice", "Rock", "Stop"]);
    expect(ids(at("Rock"))).toEqual(expect.arrayContaining(["Rock", "Pebble", "Town", "Harbor"]));
    expect(ids(at("Rock"))).not.toContain("Farm");
    expect(ids(at("Rock", { globe: true }))).toContain("Farm");
  });
  it("docks a station in low orbit beside its planet's symbol", () => {
    const s = sceneOf(wish(at("Rock")));
    const [rock, harbor] = ["Rock", "Harbor"].map((id) => s.dots.find((d) => d.node.id === id)!);
    expect(Math.hypot(harbor.x - rock.x, harbor.y - rock.y)).toBeCloseTo(rock.r + 17);
    expect(s.docks.length).toBe(2);
  });
  it("hides what is behind a globe", () => {
    const south = { ...wish(at("Rock", { globe: true })) };
    south.view = { ...south.view, pitch: -90 };
    expect(sceneOf(south).dots.map((d) => d.node.id)).not.toContain("Farm");
  });
  it("leaves only the chosen kind of outpost", () => {
    const ids = sceneOf({ ...wish(at("Rock", { globe: true })), kind: "mining" }).dots.map((d) => d.node.id);
    expect(ids).toContain("Mine");
    expect(ids).not.toContain("Farm");
  });
  it("puts a mark on what stands for its place", () => {
    const { labels } = sceneOf(wish(home("One"), [["Farm", [{ layer: "trip", stop: 2 }]]]));
    const rock = labels.find((l) => l.id === "Rock")!;
    expect(rock.note).toBe("Farm");
    expect(rock.tags.map((t) => t.text)).toEqual(["2"]);
  });
  it("draws no line from a moon to the ground", () => {
    const s = sceneOf(wish(at("Rock", { globe: true })));
    expect(s.drops.length).toBeLessThanOrEqual(1);
  });
  it("adds up a layer and keeps the best share", () => {
    const tags = tagsOf([{ layer: "items", count: 3 }, { layer: "items", count: 4 }, { layer: "ore", share: 0.1 }, { layer: "ore", share: 0.29 }, { layer: "refinery" }]);
    expect(tags.map((t) => t.text)).toEqual(["7", "29%", ""]);
    expect(tags[1].left).toBeGreaterThan(tags[0].left);
  });
});

describe("the panel", () => {
  const panel = (to: ReturnType<typeof at>, here: string | null = null) =>
    panelOf({ atlas, at: to, here: here ? node(here) : null, trip: null, kind: "", sites: [] });
  it("lists what a planet has, nearest first", () => {
    const p = panel(at("Rock"));
    expect(p.sections.map((s) => [s.id, s.rows.map((r) => r.node.id)])).toEqual([
      ["moons", ["Pebble"]],
      ["towns", ["Town", "Harbor"]],
      ["stops", ["Stop"]],
    ]);
    expect(p.surface).toBe(true);
    expect(p.sections[1].rows.map((r) => r.value)).toEqual(["On the ground", "400 km"]);
  });
  it("lists outposts by kind at the surface", () => {
    const p = panel(at("Rock", { globe: true }));
    expect(p.kinds.map((k) => k.kind).sort()).toEqual(["camp", "mining"]);
    expect(p.surface).toBe(false);
  });
  it("says how far a place is only when it knows where you are", () => {
    expect(panel(at("Ice")).figures.map((f) => f.label)).toEqual(["radius"]);
    expect(panel(at("Ice"), "Rock").figures[0]).toEqual({ value: "41 Gm", label: "from you" });
    expect(detailOf(atlas, node("Gate"), SYSTEM, node("Gate")).figures[0].value).toBe("Here");
  });
  it("offers the way on: through a gateway, to the closest places", () => {
    expect(detailOf(atlas, node("Gate"), SYSTEM, null).through?.id).toBe("Back");
    expect(detailOf(atlas, node("Farm"), "Rock", null).near.map((n) => n.node.id)).toEqual(["Mine", "Town"]);
  });
  it("finds places of every system, the best match first", () => {
    expect(search(atlas, "ro").map((n) => n.id)).toEqual(["Rock", "Stop"]);
    expect(search(atlas, "long name").map((n) => n.id)).toEqual(["Stop"]);
    expect(search(atlas, "r")).toEqual([]);
  });
});
