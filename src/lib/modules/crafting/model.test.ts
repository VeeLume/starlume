import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import type {
  BlueprintSlotView,
  BlueprintStatView,
  MaterialView,
  ModifierRangeView,
  StockStackView,
} from "$lib/bindings";
import {
  effectLines,
  evalModifier,
  evalStat,
  fmtAmount,
  fmtTime,
  fmtValue,
  heldAt,
  lacking,
  outcome,
  pctText,
  presetQuality,
  stepsOf,
  stockIndex,
  stockText,
  timesAll,
  timesCovered,
} from "./model";

/** The cases svc-data's craft.rs runs too (`crates/svc-data/tests`). */
interface SharedCases {
  modifiers: { name: string; ranges: ModifierRangeView[]; q: number; expect: { value: number; additive: boolean } | null }[];
  stats: {
    name: string;
    base: number | null;
    higherIsBetter: boolean | null;
    slots: ModifierRangeView[][][];
    qualities: number[];
    expect: { value: number | null; pct: number | null; improved: boolean | null };
  }[];
}
const shared: SharedCases = JSON.parse(readFileSync(resolve(process.cwd(), "crates/svc-data/tests/craft_cases.json"), "utf-8"));

const band = (at0: number, at1000: number, additive = false) => ({
  additive,
  startQuality: 0,
  endQuality: 1000,
  atStart: at0,
  atEnd: at1000,
});
const mod = (property: string, transform = "percent", ranges = [band(0.8, 1.2)]) => ({
  property,
  name: property,
  transform,
  ranges,
});
const material = (over: Partial<MaterialView> = {}): MaterialView => ({
  name: "Iron",
  scu: 1,
  count: null,
  minQuality: 0,
  ...over,
});
const slot = (...modifiers: ReturnType<typeof mod>[]): BlueprintSlotView => ({
  name: "Frame",
  material: material(),
  modifiers,
  bands: [],
});
const stat = (over: Partial<BlueprintStatView> = {}): BlueprintStatView => ({
  group: null,
  label: "Integrity",
  property: "hp",
  unit: " HP",
  higherIsBetter: true,
  base: 100,
  ...over,
});
const stack = (quality: number, amount: number, name = "Iron"): StockStackView => ({
  name,
  quality,
  amount,
  bulk: true,
  place: "Area18",
});

describe("a recipe's curves", () => {
  it("interpolates a band and clamps to it", () => {
    expect(evalModifier([band(0.8, 1.2)], 500)?.value).toBeCloseTo(1);
    const upper = { ...band(1, 2), startQuality: 500 };
    expect(evalModifier([upper], 100)?.value).toBeCloseTo(1);
  });

  it("picks the nearest band for a quality in a gap", () => {
    const low = { ...band(1, 1.1), endQuality: 400 };
    const high = { ...band(2, 3), startQuality: 900 };
    expect(evalModifier([low, high], 450)?.value).toBeCloseTo(1.1);
    expect(evalModifier([low, high], 850)?.value).toBeCloseTo(2);
  });

  it("adds factors across slots rather than compounding them", () => {
    const slots = [slot(mod("hp", "percent", [band(0.9, 0.9)])), slot(mod("hp", "percent", [band(0.9, 0.9)]))];
    const r = evalStat(stat(), slots, [500, 500]);
    expect(r.value).toBeCloseTo(80);
    expect(r.pct).toBeCloseTo(-20);
    expect(r.improved).toBe(false);
  });

  it("each slot reads its own quality", () => {
    const slots = [slot(mod("hp")), slot(mod("hp"))];
    expect(evalStat(stat(), slots, [1000, 0]).pct).toBeNull();
    expect(evalStat(stat(), slots, [1000, 500]).pct).toBeCloseTo(20);
  });

  it("a stat that improves as it shrinks reads a drop as better", () => {
    const r = evalStat(stat({ higherIsBetter: false }), [slot(mod("hp"))], [0]);
    expect(r.improved).toBe(true);
  });

  it("judges a negative base by the value, not the sign", () => {
    const r = evalStat(stat({ base: -30, higherIsBetter: false }), [slot(mod("hp"))], [1000]);
    expect(r.value).toBeCloseTo(-36);
    expect(r.improved).toBe(true);
  });

  it("shows a percent alone for a stat with no base", () => {
    const r = evalStat(stat({ base: null }), [slot(mod("hp"))], [1000]);
    expect(r.value).toBeNull();
    expect(r.pct).toBeCloseTo(20);
  });

  it("leaves a stat the recipe doesn't drive unchanged", () => {
    const r = evalStat(stat({ property: null }), [slot(mod("hp"))], [1000]);
    expect(r).toEqual({ value: 100, pct: null, improved: null });
  });
});

// Ships and Mining evaluate a crafted part Rust-side; both sides agree.
describe("the shared crafting cases", () => {
  for (const c of shared.modifiers) {
    it(`modifier: ${c.name}`, () => {
      const got = evalModifier(c.ranges, c.q);
      if (c.expect === null) expect(got).toBeNull();
      else {
        expect(got?.value).toBeCloseTo(c.expect.value, 4);
        expect(got?.additive).toBe(c.expect.additive);
      }
    });
  }
  for (const c of shared.stats) {
    it(`stat: ${c.name}`, () => {
      const slots = c.slots.map((mods) => slot(...mods.map((ranges) => mod("hp", "raw", ranges))));
      const r = evalStat(stat({ base: c.base, higherIsBetter: c.higherIsBetter }), slots, c.qualities);
      if (c.expect.value === null) expect(r.value).toBeNull();
      else expect(r.value).toBeCloseTo(c.expect.value, 3);
      if (c.expect.pct === null) expect(r.pct).toBeNull();
      else expect(r.pct).toBeCloseTo(c.expect.pct, 3);
      expect(r.improved).toBe(c.expect.improved);
    });
  }
});

describe("what a quality does", () => {
  const steps = [0, 500, 1000];

  it("says what the result says, also where the figure is below zero", () => {
    // A minimum of -30 °C times 1.2 is -36 °C: a drop, and a good one.
    const cold = stat({ label: "Min", property: "min", unit: "°C", base: -30, higherIsBetter: false });
    const [line] = effectLines(slot({ ...mod("min"), name: "Min Temp" }), [cold], steps);
    expect(line).toEqual({
      name: "Min temp",
      cells: [
        { text: "+20%", tone: "bad" },
        { text: "0", tone: "" },
        { text: "−20%", tone: "good" },
      ],
    });
    expect(outcome([cold], [slot(mod("min"))], [1000])[0].lines[0]).toMatchObject({ before: "−30°C", after: "−36°C", change: "−20.0%", percent: -20, tone: "good" });
  });

  it("puts effects that always go together on one line", () => {
    const recoil = (label: string) => stat({ label, property: label, base: null, higherIsBetter: false });
    const lines = effectLines(slot(mod("Recoil Kick"), mod("Recoil Handling"), mod("hp")), [recoil("Recoil Kick"), recoil("Recoil Handling"), stat()], steps);
    expect(lines.map((l) => [l.name, l.cells[2].tone])).toEqual([
      ["Recoil", "bad"],
      ["hp", "good"],
    ]);
  });

  it("calls what moves damage by that name, and shows an added amount as one", () => {
    const damage = stat({ label: "Physical Damage / Shot", property: "Impact Force" });
    expect(effectLines(slot(mod("Impact Force")), [damage], steps)[0].name).toBe("Damage");
    const pips = effectLines(slot(mod("pips", "raw", [band(-1, 2, true)])), [stat({ property: "pips", base: 8 })], [0, 1000])[0];
    expect(pips.cells).toEqual([
      { text: "−1", tone: "bad" },
      { text: "+2", tone: "good" },
    ]);
  });
});

describe("what comes out", () => {
  const resist = (label: string, base: number) => stat({ group: "Damage Resistance", label, base, unit: "%" });

  it("folds what is equal in a group, and puts what changes first", () => {
    const all = ["Physical", "Energy", "Thermal"].map((l) => resist(l, 40));
    const names = (list: typeof all) => outcome(list, [slot(mod("hp"))], [1000])[0].lines.map((l) => l.name);
    expect(names(all)).toEqual(["All"]);
    expect(names([...all, resist("Stun", 20)])).toEqual(["All but stun", "Stun"]);
    expect(names([resist("Physical", 40), resist("Energy", 40), resist("Stun", 20), resist("Thermal", 10)])).toEqual(["Physical, energy", "Stun", "Thermal"]);
    const [{ name, lines }] = outcome([stat({ label: "Ammo Speed", property: null }), stat()], [slot(mod("hp"))], [1000]);
    expect([name, ...lines.map((l) => [l.name, l.change])]).toEqual(["", ["Integrity", "+20.0%"], ["Ammo speed", ""]]);
  });
});

describe("what you hold", () => {
  const stacks = [stack(800, 1), stack(600, 2), stack(300, 5)];
  const need = (amount: number, quality = 0, name = "Iron") => ({ name, amount, quality });

  it("counts only stacks at the quality or better", () => {
    expect(heldAt(stacks, 500)).toBe(3);
    expect(heldAt(undefined, 0)).toBe(0);
  });

  it("makes a material two slots share cover both", () => {
    const stock = stockIndex([stack(500, 1.5)]);
    expect(lacking([material()], stock)).toEqual([]);
    expect(lacking([material(), material()], stock)).toEqual(["Iron"]);
    expect(timesAll([need(1), need(0.5)], stock)).toBe(1);
  });

  it("lets a slot that takes anything use what a better one can't", () => {
    // 3 at 500 or better, 8 in all: the good ones go to the slot that needs them.
    const stock = stockIndex(stacks);
    expect(timesCovered([need(3, 500), need(5)], 0, stock)).toBe(1);
    expect(timesCovered([need(3, 500), need(5)], 1, stock)).toBe(1);
    expect(timesCovered([need(3, 500), need(6)], 1, stock)).toBe(0);
    expect(timesAll([need(1, 500)], stock)).toBe(3);
  });

  it("holds a recipe to its minimum qualities", () => {
    expect(lacking([material({ minQuality: 600 })], stockIndex([stack(500, 1)]))).toEqual(["Iron"]);
  });

  it("makes nothing of a recipe with no materials", () => {
    expect(timesAll([], new Map())).toBe(0);
  });

  it("says what you hold in words", () => {
    expect(stockText(undefined, need(1), false, true)).toBe("None in stock");
    expect(stockText(stacks, need(2, 500), true, true)).toBe("3.00 SCU in stock");
    expect(stockText(stacks, need(2, 700), false, true)).toBe("Only 1.00 SCU in stock");
    expect(stockText(stacks, need(2, 900), false, true)).toBe("Best in stock is 800");
  });
});

describe("the qualities to pick from", () => {
  const bands = [100, 300, 520, 700, 1000].map((value) => ({ from: value, to: value, value }));
  const at = (over: Partial<BlueprintSlotView> = {}, min = 0): BlueprintSlotView => ({ ...slot(mod("hp")), bands, material: material({ minQuality: min }), ...over });

  it("are the material's own, from the slot's minimum up", () => {
    expect(stepsOf(at({}, 200), 500)).toEqual([300, 520, 700, 1000]);
    expect(stepsOf(at({ bands: [] }), 500)).toEqual([0, 500, 1000]);
    expect(stepsOf(at({ bands: [], modifiers: [] }), 500)).toEqual([]);
  });

  it("follow a preset", () => {
    const stock = stockIndex([stack(720, 1), stack(310, 5)]);
    expect(presetQuality("Min", at({}, 200), 500, stock)).toBe(300);
    expect(presetQuality("Base", at(), 500, stock)).toBe(520);
    expect(presetQuality("Base", at({ modifiers: [] }), 500, stock)).toBe(100);
    expect(presetQuality("Max", at(), 500, stock)).toBe(1000);
    expect(presetQuality("Best in stock", at(), 500, stock)).toBe(700);
    expect(presetQuality("Best in stock", at(), 500, stock, 3)).toBe(300);
    expect(presetQuality("Best in stock", at(), 500, new Map())).toBe(520);
  });
});

it("writes amounts and changes", () => {
  expect(fmtAmount(2.081, true)).toBe("2.08 SCU");
  expect(fmtAmount(0.004, true)).toBe("under 0.01 SCU");
  expect(fmtAmount(1, false)).toBe("1 piece");
  expect(fmtValue(-49.5, "°C")).toBe("−49.5°C");
  expect([pctText(3), pctText(-12.34), pctText(0.03)]).toEqual(["+3.0%", "−12.3%", "+0.03%"]);
});

it("formats a craft time", () => {
  expect(fmtTime(390)).toBe("6:30");
  expect(fmtTime(3725)).toBe("1:02:05");
  expect(fmtTime(null)).toBe("—");
});
