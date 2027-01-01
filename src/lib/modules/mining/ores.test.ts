import { describe, expect, it } from "vitest";
import { oreHue } from "$lib/ores";
import { partsOf } from "./ores";

const said = (rows: Parameters<typeof partsOf>[0]) => partsOf(rows).map((p) => [p.name, p.quality, Math.round(p.percent)]);

describe("a rock's parts", () => {
  it("keep every quality of an ore apart, the most common ore first", () => {
    expect(
      said([
        { name: "Beryl (Raw)", percent: 8, quality: 575 },
        { name: "Quantainium (Raw)", percent: 6, quality: 514 },
        { name: "Quantainium (Raw)", percent: 57, quality: 344 },
        { name: "Inert Material", percent: 29, quality: 0 },
      ]),
    ).toEqual([
      ["Quantainium", 344, 57],
      ["Quantainium", 514, 6],
      ["Beryl", 575, 8],
      ["Inert", null, 29],
    ]);
  });
  it("say what is not ore when the rows leave it out", () => {
    expect(said([{ name: "Raw Ice", percent: 40, quality: null }])).toEqual([
      ["Ice", null, 40],
      ["Inert", null, 60],
    ]);
    expect(said([{ name: "Raw Ice", percent: 100, quality: null }])).toEqual([["Ice", null, 100]]);
  });
});

it("an ore has one colour by all its names", () => {
  expect(oreHue("Gold (Ore)")).toBe(oreHue("Gold"));
  expect(oreHue("Raw Ice")).toBe(oreHue("Ice"));
  expect(oreHue("Something new")).toBe("var(--muted-foreground)");
});
