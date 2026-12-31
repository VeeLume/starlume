import { describe, expect, it } from "vitest";
import { best, holds, together } from "./match";

const names = (rows: string[], query: string) => best(rows, query, (r) => r);

describe("best", () => {
  it("puts the name that says it best first", () => {
    const rows = ["Drake Cutlass Black", "Cutlass Black", "Cutlass", "Uncutlassed", "Gladius"];
    expect(names(rows, "cutlass")).toEqual(["Cutlass", "Cutlass Black", "Drake Cutlass Black", "Uncutlassed"]);
  });
  it("takes the words in any order, and only with all of them", () => {
    expect(names(["Cutlass Black", "Cutlass Red"], "bla cut")).toEqual(["Cutlass Black"]);
  });
  it("does not mind capitals and accents", () => {
    expect(names(["San’tok.yāi"], "SAN’TOK.YAI")).toEqual(["San’tok.yāi"]);
  });
  it("has what is found by more than its name last", () => {
    const rows = [
      { name: "Palisade", kind: "shield" },
      { name: "Shield Module", kind: "part" },
    ];
    expect(best(rows, "shield", (r) => r.name, (r) => holds(r.kind, "shield")).map((r) => r.name)).toEqual(["Shield Module", "Palisade"]);
  });
  it("finds nothing for nothing", () => {
    expect(names(["Cutlass"], "  ")).toEqual([]);
  });
});

it("keeps the best hit's place for the rows that go together", () => {
  expect(together(["b1", "a1", "b2"], (r) => r[0])).toEqual([["b1", "b2"], ["a1"]]);
});
