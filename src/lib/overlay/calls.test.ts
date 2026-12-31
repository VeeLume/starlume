import { describe, expect, it } from "vitest";
import { EXAMPLE, EXAMPLE_BRAKE, EXAMPLE_DOWN, EXAMPLE_GO, EXAMPLE_PULL } from "$lib/maps/way/plate";
import { callOf, type CallId, flightWarnings } from "./calls";

const ALL: CallId[] = ["pull", "air", "brake", "down"];
const none = { nav: null, air: null, pull: null };

describe("the one warning over the game", () => {
  it("is what kills first", () => {
    const air = { health: 98 };
    expect(callOf({ nav: EXAMPLE_PULL, air, pull: null }, ALL)?.id).toBe("pull");
    expect(callOf({ nav: EXAMPLE_BRAKE, air, pull: null }, ALL)?.id).toBe("air");
    expect(callOf({ ...none, nav: EXAMPLE_BRAKE }, ALL)?.id).toBe("brake");
    expect(callOf({ ...none, nav: EXAMPLE_GO }, ALL)?.id).toBe("down");
    expect(callOf({ ...none, nav: EXAMPLE }, ALL)).toBeNull();
    // On the way down already: the course shows it.
    expect(callOf({ ...none, nav: EXAMPLE_DOWN }, ALL)).toBeNull();
  });

  it("says how, and the figure it is about", () => {
    expect(callOf({ ...none, nav: EXAMPLE_PULL }, ALL)).toMatchObject({ say: "Ground ahead", figure: "1.2 km" });
    // Without a target there is no figure for it.
    expect(callOf({ ...none, pull: { combat: true } }, ALL)).toMatchObject({ say: "Leave nav mode first", figure: null });
    expect(callOf({ ...none, nav: EXAMPLE_BRAKE }, ALL)).toMatchObject({ figure: "3.2 km", unit: "to stop" });
    expect(callOf({ ...none, air: { health: 98 } }, ALL)?.figure).toBe("98%");
    expect(callOf({ ...none, air: { health: 98 } }, ALL, false)?.figure).toBeNull();
  });

  it("leaves out what is off, and ground that is far", () => {
    expect(callOf({ ...none, nav: EXAMPLE_PULL, pull: { combat: false } }, ["air"])).toBeNull();
    const slow = { ...EXAMPLE_PULL, way: { ...EXAMPLE_PULL.way!, arrival: 120 } };
    expect(callOf({ ...none, nav: slow }, ALL)).toBeNull();
  });

  it("goes with the course until it is picked", () => {
    const on = (overlay_layers: string[], hidden: string[], overlay_warnings: string[] | null) =>
      flightWarnings({ overlay_layers, overlay_nav: { hidden }, overlay_warnings });
    expect(on(["nav"], [], null)).toEqual(["pull", "brake", "down"]);
    expect(on(["nav"], ["approach"], null)).toEqual(["pull", "brake"]);
    expect(on(["mining"], [], null)).toEqual([]);
    expect(on([], ["brake"], ["brake"])).toEqual(["brake"]);
  });
});
