import { describe, expect, it } from "vitest";
import type { EntryKind, PlanStep } from "$lib/bindings";
import { atlas, node } from "./fixture";
import { wholeSystem } from "./camera";
import { sceneOf } from "./scene";
import { around, awayFrom, fromContracts, fromPlans, fromStored, glowsOf, goalsOf, namesIn, nextStops, offText, placeAt, placeIn, sorted, under, type Errand } from "./yours";

const names = namesIn(atlas);
const accepted = (id: string, title: string): EntryKind => ({ type: "mission_accepted", mission_id: id, title });
const objective = (id: string, change: "New" | "Completed", text: string, objective_id: string | null = null): EntryKind => ({ type: "objective", mission_id: id, objective_id, change, text });
const ended = (id: string): EntryKind => ({ type: "mission_ended", mission_id: id, title: null, contract: null, outcome: "completed" });
const goals = (...kinds: EntryKind[]) => goalsOf(kinds.map((kind) => ({ kind })));
const step = (s: Partial<PlanStep>) => ({ id: "s", title: "Buy it", plans: ["p"], blocked: false, after: [], at: { name: "", site: "Harbor" }, cost: 1200, ...s }) as PlanStep;
const errand = (id: string, why: Errand["why"], at: string): Errand => ({ id, why, node: node(at), name: id, small: "", value: "" });

describe("what a contract still asks for", () => {
  it("is what is new and not done yet", () => {
    const open = goals(accepted("a", "Lost"), objective("a", "New", "Recover it from Farm"), objective("a", "New", "Deliver it to Town"), objective("a", "Completed", "Recover it from Farm"));
    expect(open).toEqual([{ mission: "a", objective: "", title: "Lost", text: "Deliver it to Town" }]);
  });
  it("counts up without becoming another", () => {
    expect(goals(objective("a", "New", "Deliver 0/96 SCU to Town"), objective("a", "Completed", "Deliver 96/96 SCU to Town"))).toEqual([]);
  });
  it("stays while the same is asked for once more", () => {
    const twice = [objective("a", "New", "Deliver box to Town"), objective("a", "New", "Deliver box to Town"), objective("a", "Completed", "Deliver box to Town")];
    expect(goals(...twice)).toHaveLength(1);
    expect(goals(...twice, objective("a", "Completed", "Deliver box to Town"))).toEqual([]);
  });
  it("is done once where it has an id, however often the game says it", () => {
    expect(goals(objective("a", "New", "Go to Farm", "1"), objective("a", "New", "Go to Farm", "1"), objective("a", "Completed", "Go to Farm", "1"))).toEqual([]);
  });
  it("is over with it", () => {
    expect(goals(objective("a", "New", "Go to Farm"), objective("b", "New", "Go to Mine"), ended("a")).map((g) => g.text)).toEqual(["Go to Mine"]);
  });
});

describe("the place an objective names", () => {
  it("is found by its whole name", () => {
    expect(placeIn(names, "Recover Lockbox from Farm")).toBe(node("Farm"));
    expect(placeIn(names, "Go to a Testing Site above Pebble")).toBe(node("Pebble"));
    expect(placeIn(names, "Talk to the Farmer")).toBeNull();
    expect(placeIn(names, "Protect the Ship")).toBeNull();
  });
  it("is the longer of two that fit", () => {
    expect(placeIn(names, "Go to Two Gateway")).toBe(node("Gate"));
  });
  it("is left out where it names none", () => {
    expect(fromContracts(atlas, names, goals(objective("a", "New", "Go to Asteroid Base"), objective("a", "New", "Go to Farm")), []).map((e) => e.node.id)).toEqual(["Farm"]);
  });
});

describe("the place the game marks", () => {
  const on = (id: string, by = 0): [number, number, number] => {
    const [x, y, z] = node(id).off!;
    return [x * 1e9 + by, y * 1e9, z * 1e9];
  };
  it("is the one it lies at", () => {
    expect(placeAt(atlas, on("Farm", 2000))).toBe(node("Farm"));
    expect(placeAt(atlas, on("Farm", 9000))).toBeNull();
    expect(placeAt(atlas, on("Town", 15000))).toBe(node("Town"));
  });
  it("counts from the star far out", () => {
    const [x, y, z] = node("Stop").pos;
    expect(placeAt(atlas, [x * 1e9 + 30000, y * 1e9, z * 1e9])).toBe(node("Stop"));
  });
  it("shows once for what one contract asks for there", () => {
    const open = goals(objective("a", "New", "Go to Farm"), objective("a", "New", "Clear Farm"), objective("b", "New", "Clear Farm"));
    expect(fromContracts(atlas, names, open, []).map((e) => e.name)).toEqual(["Go to Farm", "Clear Farm"]);
  });
  it("goes before the name, which may be none", () => {
    const marks = [{ mission_id: "a", objective_id: "1", at: on("Farm") }];
    const open = goals(objective("a", "New", "Deliver it to One System", "1"), objective("a", "New", "Go to Mine", "2"));
    expect(fromContracts(atlas, names, open, marks).map((e) => e.node.id)).toEqual(["Farm", "Mine"]);
  });
});

describe("what is there for you", () => {
  const all = [errand("box", "items", "Harbor"), errand("part", "plan", "Harbor"), errand("job", "contract", "Mine"), errand("ship", "items", "Den")];
  const off = (from: string) => (n: (typeof all)[number]["node"]) => awayFrom(atlas, node(from), n);

  it("takes from the plans what can be done now, somewhere", () => {
    const place = (site: string) => atlas.nodes.get(site) ?? null;
    const steps = [step({ after: ["done"] }), step({ id: "later", after: ["s"] }), step({ blocked: true }), step({ at: null }), step({ at: { name: "?", site: "Nowhere" } })];
    expect(fromPlans(steps, new Map([["p", "Fast ship"]]), place)).toMatchObject([{ node: { id: "Harbor" }, small: "Fast ship", value: "1,200 aUEC" }]);
  });
  it("says what is stored", () => {
    expect(fromStored(atlas, new Map([["Den", { items: 1421, ships: 1 }]]))[0].name).toBe("1,421 items and 1 ship");
  });
  it("names the place where its text does not", () => {
    const [at] = [errand("Buy it", "plan", "Harbor")];
    expect(under({ ...at, small: "Fast ship" })).toBe("Harbor");
    expect(under({ ...at, name: "Buy it at Harbor", small: "Fast ship" })).toBe("Fast ship");
    expect(under({ ...at, name: "Buy it at Harbor" })).toBe("Harbor");
  });
  it("lists contracts first, then plans, then what is stored", () => {
    expect(sorted(all, off("Town")).map((e) => e.id)).toEqual(["job", "part", "box", "ship"]);
  });
  it("is around a planet, a place, or in a system", () => {
    expect(around(atlas, all, "One", node("Rock"))).toHaveLength(3);
    expect(around(atlas, all, "One", node("Harbor"))).toHaveLength(2);
    expect(around(atlas, all, "Two", null).map((e) => e.id)).toEqual(["ship"]);
  });
  it("goes to the nearest places with something to do, not to a store", () => {
    const stops = nextStops(atlas, [...all, errand("far", "plan", "Stop"), errand("one", "plan", "Pebble")], off("Harbor"));
    expect(stops.map((s) => [s.show.id, s.first.id, s.more])).toEqual([
      ["Rock", "job", 1],
      ["Pebble", "one", 0],
      ["Stop", "far", 0],
    ]);
    expect(offText(awayFrom(atlas, node("Farm"), node("Farm")))).toBe("Here");
    expect(offText(awayFrom(atlas, null, node("Farm")))).toBe("");
  });
  it("glows once at the symbol that stands for it", () => {
    const system = atlas.systems.get("One")!;
    const size = { w: 800, h: 600 };
    const glows = [...glowsOf(sorted(all, off("Town")))].map(([id, why]) => ({ id, hue: why, strong: why !== "items" }));
    const s = sceneOf({ atlas, system, view: wholeSystem(system, size), ...size, middle: [400, 300], sel: "", kind: "", keep: null, marks: new Map(), legs: [], glows, blocked: [], edge: [30, 30, 770, 570] });
    expect(s.glows.map((g) => g.hue)).toContain("contract");
    expect(s.glows.length).toBeLessThanOrEqual(2);
    expect(new Set(s.glows.map((g) => `${g.x}|${g.y}`)).size).toBe(s.glows.length);
  });
});
