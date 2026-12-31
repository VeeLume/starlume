import { describe, expect, it } from "vitest";
import type { OverlayPicture, OverlayPlace, ShipRowView } from "$lib/bindings";
import { isOwn, ownSetups, pictureOf, placesIn, put, setupOptions } from "./setups";

const at = (x: number): OverlayPlace => ({ at: [x, 200], size: "normal" });
const base = { overlay_places: { rock: at(1), laser: at(2) }, overlay_ships: { DRAK_Golem: { rock: at(3) } } };
const picture = (ship: string | null): OverlayPicture => ({ ship, path: `${ship}.jpg`, width: 5760, height: 1080, at: 1 });

describe("where pieces stand in a ship", () => {
  it("is as in every ship until it has its own", () => {
    expect(placesIn(base, null)).toEqual({ rock: at(1), laser: at(2) });
    expect(placesIn(base, "DRAK_Golem")).toEqual({ rock: at(3), laser: at(2) });
    expect(placesIn(base, "ARGO_MOLE")).toEqual({ rock: at(1), laser: at(2) });
    expect([isOwn(base, "DRAK_Golem", "rock"), isOwn(base, "DRAK_Golem", "laser")]).toEqual([true, false]);
  });

  it("changes only that ship, and every ship only the base", () => {
    expect(put(base, "ARGO_MOLE", "needs", at(9))).toEqual({
      overlay_ships: { DRAK_Golem: { rock: at(3) }, ARGO_MOLE: { needs: at(9) } },
    });
    expect(put(base, null, "needs", at(9))).toEqual({ overlay_places: { ...base.overlay_places, needs: at(9) } });
  });

  it("leaves nothing behind when it is put back", () => {
    expect(put(base, "DRAK_Golem", "rock", null)).toEqual({ overlay_ships: {} });
    expect(put(base, null, "rock", { at: null, size: "normal" })).toEqual({ overlay_places: { laser: at(2) } });
    // In a ship the first place is a choice too: every ship has another one.
    const first: OverlayPlace = { at: null, size: "normal" };
    expect(put(base, "ARGO_MOLE", "rock", first).overlay_ships?.ARGO_MOLE).toEqual({ rock: first });
  });
});

describe("the picture it is arranged on", () => {
  it("is the ship's, then every ship's, then the example", () => {
    const all = [picture(null), picture("DRAK_Golem")];
    expect(pictureOf(all, "DRAK_Golem")?.ship).toBe("DRAK_Golem");
    expect(pictureOf(all, "ARGO_MOLE")?.ship).toBe(null);
    expect(pictureOf([picture("DRAK_Golem")], "ARGO_MOLE")).toBe(null);
    expect(ownSetups(base, [picture(null), picture("ARGO_MOLE")])).toEqual(["DRAK_Golem", "ARGO_MOLE"]);
  });
});

describe("what can be picked", () => {
  const ships = [
    ["ARGO_MOLE", "Argo MOLE"],
    ["DRAK_Golem", "Drake Golem"],
    ["RSI_Galaxy", "RSI Galaxy"],
  ].map(([recordName, name]) => ({ recordName, name }) as ShipRowView);

  it("names each ship once, the one you sit in first", () => {
    const seen = setupOptions(ships, "ARGO_MOLE", ["DRAK_Golem", "ARGO_MOLE"], null).map((o) => [o.group ?? "", o.label]);
    expect(seen).toEqual([
      ["", "Every ship"],
      ["You sit in", "Argo MOLE"],
      ["With their own", "Drake Golem"],
      ["All ships", "RSI Galaxy"],
    ]);
  });

  it("has the picked one also without the game's data", () => {
    expect(setupOptions(null, null, [], "DRAK_Golem").map((o) => o.label)).toEqual(["Every ship", "DRAK Golem"]);
  });
});
