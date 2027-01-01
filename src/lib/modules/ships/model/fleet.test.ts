import { describe, expect, it } from "vitest";
import type { FleetGunView, FleetShipView, ShipRowView } from "$lib/bindings";
import { armourSoaks, damages, hullNeeds, shieldNeeds, timesAgainst } from "./fight";
import { fleetOf } from "./fleet";

const gun = (physical: number, energy: number, window: number): FleetGunView => ({
  item: `${physical}/${energy}`,
  name: "Gun",
  size: 3,
  count: 1,
  turret: false,
  shot: { physical, energy, distortion: 0 },
  burst: window,
  sustained: window,
  window,
});
const figures = (guid: string, more: Partial<FleetShipView> = {}): FleetShipView => ({
  guid,
  guns: [],
  missiles: 0,
  shieldSize: 1,
  shieldHealth: 1000,
  shieldRegen: 0,
  shieldResistance: { physical: 0.5, energy: 0.5, distortion: 0 },
  shieldAbsorption: { physical: 0.8, energy: 1, distortion: 1 },
  armorHealth: 1000,
  deflection: { physical: 40, energy: 20, distortion: 0 },
  hullDamage: { physical: 1, energy: 1, distortion: 1 },
  durability: { physical: 1, energy: 1, distortion: 1 },
  hullHealth: 5000,
  vitalHealth: 2000,
  scmSpeed: 200,
  boostSpeed: 500,
  navSpeed: 1200,
  quantum32Gm: 100,
  quantumRange: 100,
  dimensions: [10, 20, 5],
  em: 0,
  ir: 0,
  ...more,
});
const row = (guid: string, more: Partial<ShipRowView> = {}) => ({ guid, name: guid, base: null, ground: false, gravlev: false, ...more }) as ShipRowView;

describe("a fight", () => {
  const f = figures("a");
  it("counts what the shields cancel and let through", () => {
    expect(shieldNeeds(f, "energy")).toBe(2000);
    expect(shieldNeeds(f, "physical")).toBe(2500);
  });
  it("has the armour hold back less the more it is worn", () => {
    // 1,000 damage wear it out, 625 of them reach the hull.
    expect(hullNeeds(f, "energy")).toBeCloseTo(1000 + 2000 - 625);
    expect(armourSoaks(f)).toBeCloseTo(375);
    expect(armourSoaks(figures("b", { armorHealth: 0 }))).toBe(0);
    // A hull that goes first: never more than what wears the armour out.
    const thin = figures("c", { vitalHealth: 300 });
    expect(hullNeeds(thin, "energy")).toBeGreaterThan(300);
    expect(hullNeeds(thin, "energy")).toBeLessThan(1000);
  });
  it("needs a shot above the armour's deflection, in its own kind", () => {
    expect(damages({ physical: 40, energy: 0, distortion: 0 }, f)).toBe(false);
    expect(damages({ physical: 41, energy: 0, distortion: 0 }, f)).toBe(true);
    expect(damages({ physical: 0, energy: 21, distortion: 0 }, f)).toBe(true);
    expect(damages({ physical: 0, energy: 0, distortion: 900 }, f)).toBe(false);
  });
  it("takes the hull only with the guns that get past the armour", () => {
    const weak = gun(0, 10, 500);
    const strong = gun(0, 100, 500);
    expect(timesAgainst([weak], f)).toEqual({ shields: 4, hull: null });
    const t = timesAgainst([weak, strong], f);
    expect(t.shields).toBe(2);
    expect(t.hull).toBeCloseTo(2375 / 500);
  });
});

describe("the fleet", () => {
  const ids = Array.from({ length: 9 }, (_, i) => `s${i}`);
  const ships = ids.map((g, i) => figures(g, { guns: [gun(0, 50, 100 * 2 ** (i / 2))] }));
  it("rates a ship in its class and not an edition's twin twice", () => {
    const rows = [...ids.map((g) => row(g)), row("twin", { base: "s4" })];
    const fleet = fleetOf([...ships, figures("twin", { guns: ships[4].guns })], rows);
    expect(fleet.count).toBe(9);
    const dps = (g: string) => fleet.of(g)!.ratings.find((r) => r.id === "dps")!;
    expect(dps("s4").points).toBe(5);
    expect(dps("s8").points).toBe(9);
    expect(dps("twin").points).toBe(5);
    expect(fleet.of("s4")!.cls.count).toBe(9);
  });
  it("shows a size without rating it", () => {
    const fleet = fleetOf([...ships, figures("big", { dimensions: [20, 40, 10] })], [...ids, "big"].map((g) => row(g)));
    const size = fleet.of("big")!.ratings.find((r) => r.id === "size")!;
    expect(size).toMatchObject({ points: null, text: "4.0×" });
  });
  it("puts a ship by the shields it takes, and what hovers with the vehicles", () => {
    const fleet = fleetOf(
      [figures("m", { shieldSize: 2 }), figures("xl", { shieldSize: 4 }), figures("built-in", { shieldSize: null }), figures("bike", { shieldSize: 1 }), figures("rover", { shieldSize: 0 })],
      [row("m"), row("xl"), row("built-in"), row("bike", { gravlev: true }), row("rover", { ground: true })],
    );
    expect(["m", "xl", "built-in", "bike", "rover"].map((g) => fleet.classOf(g).id)).toEqual(["medium", "large", "large", "vehicles", "vehicles"]);
  });
  it("has a dash for a ship without guns", () => {
    const fleet = fleetOf([...ships, figures("bare")], [...ids, "bare"].map((g) => row(g)));
    expect(fleet.of("bare")!.ratings[0]).toMatchObject({ points: null, text: "–", raw: "no guns" });
  });
});
