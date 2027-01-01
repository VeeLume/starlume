import { describe, expect, it } from "vitest";
import type { CatalogShipsView } from "$lib/bindings";
import { NO_FACTION, findShips, groupShips, kindOf, narrowShips, partGroups, partsThatFit, shipFactions, shipsOf, type ShipFilter } from "./ships";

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
    expect(cutlass.factions.map((f) => [f.name, f.titles])).toEqual([
      ["Eckhart Security", [["Security Needed", 1]]],
      ["No faction", [["Ambush", 1]]],
    ]);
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

  it("sorts a ship by the first of its roles", () => {
    expect(kindOf("Light Freight / Medium Fighter")).toEqual({ kind: "Freight", part: "Light" });
    expect(kindOf("Stealth Bomber")).toEqual({ kind: "Gunships and bombers", part: "Bombers" });
    expect(kindOf("Heavy Gunship")).toEqual({ kind: "Gunships and bombers", part: "Gunships" });
    expect(kindOf("Heavy Fighter / Bomber")).toEqual({ kind: "Fighters", part: "Heavy" });
    expect(kindOf("Snub Fighter")).toEqual({ kind: "Fighters", part: "Other" });
    expect(kindOf("Starter / Pathfinder")).toEqual({ kind: "Starters", part: "Pathfinder" });
    expect(kindOf("Heavy Refueling")).toEqual({ kind: "Industry", part: "Refueling" });
    expect(kindOf("Frigate")).toEqual({ kind: "Warships", part: "Frigates" });
    expect(kindOf("Medical")).toEqual({ kind: "Other", part: "Medical" });
    expect(kindOf(null)).toEqual({ kind: "Other", part: "Other" });
  });

  it("counts a mission the game names itself, without showing its slot", () => {
    const [ship] = shipsOf(
      view({
        missions: [
          { title: "[Contractor|Title]", faction: null },
          { title: "Bounty: [TargetName]", faction: null },
        ],
      }),
    );
    expect(ship.factions).toEqual([{ key: NO_FACTION, name: "No faction", count: 2, titles: [["Bounty: target", 1]], unnamed: 1 }]);
  });

  const all: ShipFilter = { kind: "", carries: "", faction: "", rare: "" };

  it("narrows by kind, part and faction together, each countable without itself", () => {
    const ships = shipsOf(view());
    const names = (f: Partial<ShipFilter>, but?: keyof ShipFilter) => narrowShips(ships, { ...all, ...f }, but).map((s) => s.name);
    expect(names({ carries: "js400" })).toEqual(["Drake Cutlass Black"]);
    expect(names({ faction: "Eckhart Security" })).toEqual(["Drake Cutlass Black"]);
    expect(names({ faction: NO_FACTION })).toHaveLength(2);
    expect(names({ kind: "Other", carries: "js400" })).toEqual([]);
    expect(names({ kind: "Other", carries: "js400" }, "kind")).toEqual(["Drake Cutlass Black"]);
  });

  it("lists the parts no shop sells, or all of them while prices are unread", () => {
    const rows = (v: CatalogShipsView, priced: boolean) => partGroups(shipsOf(v), priced).map((g) => [g.name, ...g.parts.map((p) => `${p.part.name} ${p.count}`)]);
    expect(rows(view(), true)).toEqual([
      ["Power plants", "JS-400 1"],
      ["Radars", "Chernykh 2"],
    ]);
    expect(rows(view({ pricesAt: null }), false)).toContainEqual(["Ship weapons", "Panther Repeater 2", "M5A Cannon 1"]);
    expect(shipFactions(shipsOf(view())).map((f) => [f.key, f.count])).toEqual([
      ["Eckhart Security", 1],
      [NO_FACTION, 2],
    ]);
  });

  it("heads the list by what is worth a look, a kind by its parts", () => {
    const ships = shipsOf(view());
    const labels = (sort: string, f: Partial<ShipFilter> = {}) => groupShips(narrowShips(ships, { ...all, ...f }), sort, { ...all, ...f }, true).map((g) => g.label);
    expect(labels("parts")).toEqual(["With parts no shop sells"]);
    expect(labels("parts", { kind: "Freight" })).toEqual(["Medium freight"]);
    expect(labels("name")).toEqual(["Ships"]);
  });

  it("shows as many parts as have room, the first always", () => {
    expect(partsThatFit(["Mirage", "JS-400", "Umbra", "FR-76"], 336)).toBe(3);
    expect(partsThatFit(["Ardor-2 Salvaged Repeater", "Yeng'tu Repeater"], 336)).toBe(1);
    expect(partsThatFit(["Ardor-2 Salvaged Repeater"], 100)).toBe(1);
    expect(partsThatFit([], 336)).toBe(0);
  });
});
