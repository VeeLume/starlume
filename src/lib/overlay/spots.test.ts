import { describe, expect, it } from "vitest";
import { dragged, REF, spotOf } from "./spots";

const at = (x: number, y: number, size: "small" | "normal" | "large" = "normal") => ({ at: [x, y] as [number, number], size });

describe("where a piece of the overlay stands", () => {
  it("is its own place until it is moved", () => {
    expect(spotOf("rock", {}, REF)).toEqual({ left: 2160, top: 470, s: 1 });
    expect(spotOf("rock", { rock: at(100, 200) }, REF)).toEqual({ left: 100, top: 200, s: 1 });
  });

  it("follows the height of a screen and stands off its middle, as the game's HUD does", () => {
    expect(spotOf("rock", {}, { w: 1280, h: 720 })).toEqual({ left: 1080, top: 235, s: 0.5 });
    expect(spotOf("rock", {}, { w: 3440, h: 1440 }).left).toBe(2600);
    expect(spotOf("warnings", {}, { w: 3440, h: 1440 }).left).toBe(1720);
  });

  it("stays on the screen, also made larger and on a narrow one", () => {
    const large = spotOf("rock", { rock: at(2300, 200, "large") }, REF);
    expect(large.left + 340 * large.s).toBeCloseTo(REF.w - 14);
    const narrow = spotOf("rock", {}, { w: 1920, h: 1440 });
    expect(narrow.left + 340).toBeLessThanOrEqual(1920);
    expect(spotOf("needs", {}, { w: 1920, h: 1440 }).left).toBe(14);
  });

  it("is dragged from where it is seen", () => {
    expect(dragged("rock", {}, -100, 50)).toEqual([2060, 520]);
    expect(dragged("rock", {}, 5000, 5000)).toEqual([2206, 1100]);
    // The warnings by their middle.
    expect(dragged("warnings", {}, 0, 100)).toEqual([1280, 336]);
    expect(dragged("warnings", {}, -5000, 0)).toEqual([294, 236]);
  });

  it("reaches the outer monitors of a wide screen", () => {
    const three = { w: 5760, h: 1080 };
    // As high as 1440 it is 7680 wide: 2560 more on each side.
    expect(dragged("rock", {}, -100, 50, three)).toEqual([2060, 520]);
    expect(dragged("rock", {}, -9000, 0, three)).toEqual([-2546, 470]);
    expect(dragged("rock", {}, 9000, 0, three)).toEqual([4766, 470]);
    // Seen there where it was dragged to.
    expect(spotOf("rock", { rock: at(-2546, 470) }, three).left).toBeCloseTo(14 * 0.75);
  });
});
