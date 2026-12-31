import { expect, it } from "vitest";
import type { AreaView, PlaceNodeView } from "$lib/bindings";
import type { Atlas } from "$lib/maps/star/atlas";
import { artOf, picturesBy } from "./places";

const node = (id: string, name: string, kind: string, children: PlaceNodeView[] = []): PlaceNodeView => ({ id, name, kind, areas: [], count: 0, restStop: null, groups: [], children });
const area = (name: string, places: [string, string][]): AreaView => ({ id: name, name, fromRecord: false, rocks: [], places: places.map(([id, name]) => ({ id, name })) });
const atlas = {
  nodes: new Map([
    ["cru", { kind: "planet", hue: "--hue-apricot" }],
    ["yela", { kind: "moon", hue: "--hue-apricot" }],
    ["mic", { kind: "planet", hue: "--hue-sky" }],
  ]),
} as unknown as Atlas;
const pics = picturesBy(atlas, [
  { name: "Stanton", nodes: [node("cru", "Crusader", "body", [node("c1", "CRU L1", "lpoint")]), node("mic", "microTech", "body", [node("m1", "MIC L1", "lpoint")])] },
]);

it("shows bodies and belts first, then one rock for the points of a planet", () => {
  const got = pics.areas([
    area("Lagrange E", [["c1", "CRU L1"], ["c2", "CRU L2-A"], ["m1", "MIC L1"], ["x", "Mining Claim #01"]]),
    area("Aaron Halo", [["star", "Stanton"]]),
    area("Yela", [["yela", "Yela"]]),
  ]);
  expect(got.map((p) => [p.kind, p.name, p.hue])).toEqual([
    ["rock", "Aaron Halo", "--muted-foreground"],
    ["body", "Yela", "--hue-apricot"],
    ["rock", "CRU L1", "--hue-apricot"],
    ["rock", "MIC L1", "--hue-sky"],
  ]);
});

it("draws a place the same way each time, in a few shades", () => {
  const yela = pics.node(node("yela", "Yela", "body"));
  expect(artOf(yela)).toBe(artOf({ ...yela }));
  for (const p of [yela, pics.areas([area("Aaron Halo", [["star", "Stanton"]])])[0]]) {
    const tones = artOf(p).map((s) => s.tone);
    expect(new Set(tones).size).toBe(tones.length);
    expect(tones.length).toBeLessThan(14);
  }
});
