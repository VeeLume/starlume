import { describe, expect, it } from "vitest";
import { fit, middle, pan, place, scaleBar, zoom, type Box, type Mark, type Stage, type View } from "./view";

const stage: Stage = { w: 1000, h: 600, free: [100, 0, 700, 600] };
const mark = (id: string, x: number, y: number, over: Partial<Mark> = {}): Mark => ({ id, at: [x, y], name: "Fuse", rank: 3, kind: "spot", ...over });
/** Where a point of the plan is on screen. */
const screen = (v: View, x: number, y: number) => {
  const [cx, cy] = middle(stage);
  return [cx + (x - v.x) * v.s, cy - (y - v.y) * v.s];
};

describe("moving", () => {
  const box: Box = [0, 0, 100, 40];
  const whole = fit(box, stage);

  it("fits the whole floor between the panels", () => {
    const [left, top] = screen(whole, 0, 40);
    const [right, bottom] = screen(whole, 100, 0);
    expect(left).toBeGreaterThanOrEqual(100);
    expect(right).toBeLessThanOrEqual(700);
    expect(top).toBeGreaterThanOrEqual(0);
    expect(bottom).toBeLessThanOrEqual(600);
  });

  it("keeps the point under the cursor in place while zooming", () => {
    const at: [number, number] = [120, -80];
    const under = (v: View) => [v.x + at[0] / v.s, v.y - at[1] / v.s];
    const closer = zoom(whole, 2, whole, at);
    expect(closer.s).toBeCloseTo(whole.s * 2);
    expect(under(closer)[0]).toBeCloseTo(under(whole)[0]);
    expect(under(closer)[1]).toBeCloseTo(under(whole)[1]);
  });

  it("never loses the floor", () => {
    expect(pan(whole, 1e6, 1e6, box)).toMatchObject({ x: 0, y: 40 });
    expect(zoom(whole, 1e-6, whole).s).toBeCloseTo(whole.s * 0.6);
    expect(zoom(whole, 1e6, whole).s).toBe(40);
  });

  it("keeps the scale bar within its place at every zoom", () => {
    for (let s = 0.2; s <= 40; s *= 1.1) expect(scaleBar(s) * s).toBeLessThanOrEqual(120);
  });
});

describe("marks", () => {
  const view: View = { x: 0, y: 0, s: 5 };

  it("moves two marks on one spot apart, the picked one staying put", () => {
    const placed = place([mark("a", 0, 0), mark("b", 0, 0)], view, stage, [], "b");
    const [a, b] = ["a", "b"].map((id) => placed.find((p) => p.id === id)!);
    expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan(24);
    expect([b.x, b.y]).toEqual(middle(stage));
  });

  it("puts a name on another side when a panel is in the way", () => {
    const [cx, cy] = middle(stage);
    const right: Box = [cx + 12, cy - 20, cx + 200, cy + 20];
    expect(place([mark("a", 0, 0)], view, stage, [])[0].side).toBe("r");
    expect(place([mark("a", 0, 0)], view, stage, [right])[0].side).toBe("l");
  });

  it("keeps a spot without room for its name, and leaves out a room name", () => {
    const all: Box = [0, 0, 1000, 600];
    const placed = place([mark("a", 0, 0), mark("r", 20, 0, { kind: "room", rank: 4 })], view, stage, [all]);
    expect(placed.map((p) => [p.id, p.side])).toEqual([["a", null]]);
  });
});
