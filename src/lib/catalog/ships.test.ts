import { describe, expect, it } from "vitest";
import type { CatalogShipsView } from "$lib/bindings";
import { findShips, partText, shipsOf } from "./ships";

const view = (over: Partial<CatalogShipsView> = {}): CatalogShipsView => ({
  parts: [
    { guid: "panther", name: "Panther Repeater", itemType: "WeaponGun", stat: "S3", price: 36308 },
    { guid: "chernykh", name: "Chernykh", itemType: "Radar", stat: "S2", price: null },
    { guid: "js400", name: "JS-400", itemType: "PowerPlant", stat: "S2", price: null },
    { guid: "m5a", name: "M5A Cannon", itemType: "WeaponGun", stat: "S3", price: 75145 },
  ],
  missions: [
    { title: "Security Needed", faction: "Eckhart Security" },
    { title: "Ambush", faction: null },
  ],
  ships: [
    { name: "Aegis Gladius", role: null, loadouts: 1, parts: [{ part: 0, carrying: 1 }, { part: 1, carrying: 1 }], missions: [1] },
    {
      name: "Drake Cutlass Black",
      role: "Medium Freight",
      loadouts: 32,
      parts: [
        { part: 0, carrying: 32 },
        { part: 1, carrying: 32 },
        { part: 2, carrying: 3 },
        { part: 3, carrying: 3 },
      ],
      missions: [0, 1],
    },
  ],
  pricesAt: 1,
  ...over,
});

describe("mission ships", () => {
  it("leads with the parts no shop sells, the rarest first", () => {
    const [cutlass, gladius] = shipsOf(view());
    expect(cutlass.name).toBe("Drake Cutlass Black");
    expect(cutlass.parts.map((p) => p.name)).toEqual(["JS-400", "Chernykh", "M5A Cannon", "Panther Repeater"]);
    expect(cutlass.unsold).toHaveLength(2);
    expect(cutlass.missions.map((m) => m.title)).toEqual(["Ambush", "Security Needed"]);
    expect(gladius.unsold.map((p) => p.name)).toEqual(["Chernykh"]);
  });

  it("calls nothing unsold before prices were read", () => {
    expect(shipsOf(view({ pricesAt: null })).every((s) => !s.unsold.length)).toBe(true);
  });

  it("finds a ship by its name, a part or a mission", () => {
    const ships = shipsOf(view());
    const names = (q: string) => findShips(ships, q).map((s) => s.name);
    expect(names("cutlass")).toEqual(["Drake Cutlass Black"]);
    expect(names("js-400")).toEqual(["Drake Cutlass Black"]);
    expect(names(" Security  needed")).toEqual(["Drake Cutlass Black"]);
    expect(names("chernykh")).toHaveLength(2);
    expect(names("needed gladius")).toEqual([]);
    expect(names("")).toHaveLength(2);
  });

  it("says how many loadouts carry a part, when there is more than one", () => {
    const [cutlass, gladius] = shipsOf(view());
    expect(partText(cutlass.parts[0], cutlass.loadouts)).toBe("S2 power plant, in 3 of 32 loadouts");
    expect(partText(gladius.parts[0], gladius.loadouts)).toBe("S2 radar");
  });
});
