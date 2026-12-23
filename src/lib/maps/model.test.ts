import { describe, expect, it } from "vitest";
import type { Floor, MapSiteView, PlaceMap } from "$lib/bindings";
import { area, finds, mainFloor, spotsOf, storeys, tabName } from "./model";

type Shape = Floor["ground"];
/** A square of `m` metres. */
const square = (m: number): Shape => [[[[0, 0], [m * 100, 0], [m * 100, m * 100], [0, m * 100]]]];

const floor = (over: Partial<Floor>): Floor => ({
  part: 0,
  z: 0,
  ground: square(10),
  levels: [],
  walls: [],
  things: [],
  stairs: [],
  doors: [],
  rooms: [],
  places: [],
  ...over,
});
const mapOf = (...floors: Floor[]) => ({ floors }) as unknown as PlaceMap;

describe("floors", () => {
  it("measures ground without its holes", () => {
    const [[outer]] = square(10);
    const [[hole]] = square(2);
    expect(area([[outer, hole]])).toBe(96);
  });

  it("opens on the largest and names the others by their height over it", () => {
    const map = mapOf(floor({ z: -8 }), floor({ z: 0, ground: square(50) }), floor({ z: 4.2 }));
    expect(mainFloor(map)).toBe(1);
    expect(storeys(map).map((s) => [s.index, s.name])).toEqual([
      [2, "4 m up"],
      [1, "Main floor"],
      [0, "8 m down"],
    ]);
  });

  it("lists the main floor's part first, whatever its number", () => {
    const map = mapOf(floor({ part: 0, z: 30 }), floor({ part: 1, z: 0, ground: square(50) }), floor({ part: 1, z: 5 }));
    expect(storeys(map).map((s) => [s.index, s.part])).toEqual([
      [2, 0],
      [1, 0],
      [0, 1],
    ]);
  });
});

describe("spots", () => {
  it("lists a door that needs something, not a plain one", () => {
    const doors = [
      { z: 0, line: [[0, 0], [200, 0]], needs: "fuse" },
      { z: 0, line: [[0, 500], [200, 500]], needs: null },
    ] as Floor["doors"];
    const [door, ...rest] = spotsOf(mapOf(floor({ doors })));
    expect(rest).toEqual([]);
    expect(door).toMatchObject({ kind: "door_fuse", at: [1, 0], floor: 0 });
  });

  it("numbers what shares a name across floors, and leaves a single one alone", () => {
    const fuse = (x: number) => ({ kind: "fuse", name: "Fuse", at: [x, 0], z: 0 });
    const places = (...p: unknown[]) => p as Floor["places"];
    const map = mapOf(
      floor({ z: 5, places: places(fuse(100)) }),
      floor({ ground: square(50), places: places(fuse(900), fuse(200), { kind: "safe", name: "Safe", at: [0, 0], z: 0 }) }),
    );
    const names = spotsOf(map).map((s) => [s.name, s.floor, s.at[0]]);
    expect(names).toContainEqual(["Fuse 1", 0, 1]);
    expect(names).toContainEqual(["Fuse 2", 1, 2]);
    expect(names).toContainEqual(["Fuse 3", 1, 9]);
    expect(names).toContainEqual(["Safe", 1, 0]);
  });
});

describe("names and search", () => {
  const site = (id: string, name: string, part: string | null) => ({ id, name, part }) as MapSiteView;

  it("tells apart two maps of one place", () => {
    const a = site("a", "Checkmate", "Contested Zone");
    const b = site("b", "Checkmate", "Reward deck");
    const c = site("c", "Ruin Station", "Ghost Arena");
    expect([a, b, c].map((s) => tabName(s, [a, b, c]))).toEqual(["Checkmate", "Checkmate, reward deck", "Ruin Station"]);
    expect([a, b].map((s) => tabName(s, [a, b]))).toEqual(["Contested Zone", "Reward deck"]);
  });

  it("wants every word, in any field and case", () => {
    expect(finds("pyro check", "Checkmate", null, "Pyro")).toBe(true);
    expect(finds("pyro onyx", "Checkmate", null, "Pyro")).toBe(false);
    expect(finds("", "Checkmate")).toBe(true);
  });
});
