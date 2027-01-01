import { describe, expect, it } from "vitest";
import type { FleetShipView, ShipRowView } from "$lib/bindings";
import type { Gun } from "./fight";
import { barsOf, dpsShare, groupTargets, scaleOf, targetsOf, timeText } from "./targets";

const gun = (name: string, physical: number, energy: number, window = 100) => ({ item: name, name, size: 1, count: 1, turret: false, shot: { physical, energy, distortion: 0 }, window }) as Gun;
const ship = (guid: string, armour: number) =>
  ({
    guid,
    shieldHealth: 1000,
    shieldResistance: null,
    shieldAbsorption: null,
    armorHealth: 0,
    deflection: { physical: armour, energy: armour, distortion: 0 },
    hullDamage: null,
    durability: null,
    vitalHealth: 1000,
    dimensions: [1, 1, 1],
    guns: [],
  }) as unknown as FleetShipView;
const rows = ["thin", "thick", "wall"].map((guid) => ({ guid, name: guid, role: "", ground: false }) as unknown as ShipRowView);

describe("targets", () => {
  const guns = [gun("CF-117 Bulldog", 0, 200), gun("Mantis GT-220", 40, 0)];
  const t = targetsOf(guns, [ship("thin", 10), ship("thick", 100), ship("wall", 500)], rows);
  it("say which guns get past the armour", () => {
    expect(t.targets.map((x) => x.by)).toEqual([[true, true], [true, false], [false, false]]);
    expect(t.guns.map((g) => [g.short, g.hurts])).toEqual([["CF-117", 2], ["GT-220", 1]]);
    expect(t.hurts).toBe(2);
  });
  it("take the shields with every gun and the hull with those that damage it", () => {
    expect(t.targets.map((x) => [x.shields, x.hull])).toEqual([[5, 5], [5, 10], [5, null]]);
    expect(dpsShare(guns, t.targets[1].figures)).toEqual({ does: 100, all: 200 });
  });
  it("stand in groups, every gun first", () => {
    expect(groupTargets(t.targets, t.guns).map((g) => g.label)).toEqual(["Every gun", "CF-117", "No gun"]);
  });
  it("are counted once in a strip", () => {
    const bars = barsOf(t.targets, t.guns[0], 0, scaleOf(t.targets, t.guns));
    expect(bars.reduce((n, b) => n + b.ships.length, 0)).toBe(3);
    expect(bars.filter((b) => b.hit).reduce((n, b) => n + b.ships.length, 0)).toBe(2);
  });
  it("read their times", () => {
    expect([0, 0.4, 8, 125, 4000, null].map(timeText)).toEqual(["none", "<1 s", "8 s", "2 min", "1 h 7 min", "–"]);
  });
});
