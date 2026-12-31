import { describe, expect, it } from "vitest";
import { brightness, darkOf } from "./light";

const pixels = (...greys: number[]) => new Uint8ClampedArray(greys.flatMap((g) => [g, g, g, 255]));

describe("how dark the shade gets", () => {
  it("is light over space and darkest over a bright sky", () => {
    expect([darkOf(0.05), darkOf(0.3), darkOf(0.95)]).toEqual([0, 0, 1]);
    expect(darkOf(0.575)).toBeCloseTo(0.5);
  });

  it("counts a mostly bright spot, not a few lines on it", () => {
    expect(brightness(pixels(...Array(95).fill(10), ...Array(5).fill(255)))).toBeLessThan(0.1);
    expect(brightness(pixels(...Array(40).fill(10), ...Array(60).fill(230)))).toBeCloseTo(0.9, 1);
    expect(brightness(pixels())).toBe(0);
  });
});
