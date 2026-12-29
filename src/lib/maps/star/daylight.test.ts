import { describe, expect, it } from "vitest";
import { lasting, lightAt, sunOf, turnOf } from "./daylight";
import { RAD, dot, type Vec } from "./vec";

/** On the ground, by degrees. */
const spot = (lat: number, lon: number): Vec => [Math.cos(lat * RAD) * Math.cos(lon * RAD), Math.cos(lat * RAD) * Math.sin(lon * RAD), Math.sin(lat * RAD)];

describe("how far a body has turned", () => {
  // The game's position display says where one is in the system and on the
  // body: the angle between both is the turn. Times are the game server's.
  const seen: [string, number, Vec, string, Vec, Vec][] = [
    ["Monox", 3.1099999, [6057267224.822, -8724931013.965, 0], "2026-12-27T15:22:15.2Z", [6057314715.0, -8724476650.9, 0], [374407.1, -261758.8, 0]],
    ["Bloom", 5.0300002, [-16103894576.057, 7587938602.348, 0], "2026-12-28T17:23:00.9Z", [-16103582977.1, 7587665680.0, 0], [-381841.2, -160483.2, 0]],
    ["Pyro VI", 2.8699999, [-48118274188.843, 48503131057.296, 0], "2026-12-27T04:46:15.2Z", [-48118074597.8, 48503329563.0, 0], [-156834.0, 233584.6, 0]],
  ];
  it.each(seen)("%s, as the game showed it", (_, hours, middle, when, system, own) => {
    const measured = Math.atan2(system[1] - middle[1], system[0] - middle[0]) - Math.atan2(own[1], own[0]);
    const off = turnOf(hours, Date.parse(when)) - measured;
    expect(Math.abs(Math.atan2(Math.sin(off), Math.cos(off)))).toBeLessThan(0.1 * RAD);
  });
});

describe("where there is day", () => {
  const body = { pos: [10, 0, 0] as Vec, day: 2.5 };
  const now = Date.parse("2026-12-29T12:00:00Z");
  const noon = (at: number) => Math.atan2(sunOf(body, at)[1], sunOf(body, at)[0]) / RAD;

  it("comes round once a day", () => {
    const later = sunOf(body, now + 2.5 * 3600_000);
    expect(dot(sunOf(body, now), later)).toBeCloseTo(1, 3);
    expect(dot(sunOf(body, now), sunOf(body, now + 1.25 * 3600_000))).toBeCloseTo(-1, 3);
  });
  it("sets a quarter of a day after noon, and rises half a day later", () => {
    const at = spot(20, noon(now));
    expect(lightAt(body, at, now)).toMatchObject({ day: true, turns: expect.closeTo((2.5 * 3600) / 4, 0) });
    const evening = lightAt(body, at, now + (2.5 / 4) * 3600_000 + 60_000);
    expect(evening).toMatchObject({ day: false, turns: expect.closeTo((2.5 * 3600) / 2 - 60, 0) });
    expect(lightAt(body, at, now + evening.turns! * 1000 + (2.5 / 4) * 3600_000 + 120_000).day).toBe(true);
  });
  it("counts to the sunrise on both sides of midnight", () => {
    for (const lon of [170, 190]) expect(lightAt(body, spot(0, noon(now) + lon), now)).toMatchObject({ day: false, turns: expect.closeTo((2.5 * 3600 * (270 - lon)) / 360, 0) });
  });
  it("never sets where a body does not turn, or the sun stays over the pole", () => {
    expect(lightAt({ pos: [10, 0, 0], day: null }, [-1, 0, 0], now)).toEqual({ day: true, turns: null });
    expect(lightAt({ pos: [1, 0, -10], day: 2.5 }, spot(89, 0), now)).toEqual({ day: true, turns: null });
  });
  it("says how long", () => {
    expect([20, 540, 3600, 10_330].map(lasting)).toEqual(["1 min", "9 min", "1 h", "2 h 52 min"]);
  });
});
