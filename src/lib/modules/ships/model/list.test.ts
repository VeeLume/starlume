import { describe, expect, it } from "vitest";
import type { ListShip } from "./list";
import { groupShips } from "./list";

const ship = (name: string, cargo: number | null, price: number | null) => ({ ship: { guid: name, name, cargo }, market: price === null ? null : { buy: { price } }, owned: 0 }) as unknown as ListShip;
const list = [ship("a", 10, 500), ship("b", null, null), ship("c", 30, 200)];
const order = (sort: string, turned = false) => groupShips(list, sort, "", false, [], null, turned)[0].ships.map((s) => s.ship.name).join("");

describe("the list of ships", () => {
  it("sorts by a figure both ways, and leaves ships without it at the end", () => {
    expect([order("cargo"), order("cargo", true)]).toEqual(["cab", "acb"]);
    expect([order("buy"), order("buy", true)]).toEqual(["cab", "acb"]);
  });
});
