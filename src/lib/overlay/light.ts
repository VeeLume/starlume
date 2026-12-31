// How dark the shade under a piece of the overlay is: over space the game
// shows through, over a bright sky the text needs more under it.
// overlay_glass.rs measures the game; the Overlay page measures its picture of
// it here, the same way.

import { REF } from "./spots";

/** Up to this bright the light shade does, and from this on it is darkest. */
const FROM = 0.3;
const FULL = 0.85;

/** How much darker than its lightest the shade is, 0 to 1. */
export const darkOf = (light: number): number => Math.min(1, Math.max(0, (light - FROM) / (FULL - FROM)));

/** So much of a spot is darker than what counts as its brightness. */
const DARKER = 0.8;

/** The brightness of a picture's pixels (RGBA), 0 to 1. */
export function brightness(pixels: Uint8ClampedArray): number {
  const luma: number[] = [];
  for (let i = 0; i < pixels.length; i += 4) luma.push((pixels[i] * 54 + pixels[i + 1] * 183 + pixels[i + 2] * 19) / 256);
  if (!luma.length) return 0;
  luma.sort((a, b) => a - b);
  return luma[Math.min(luma.length - 1, Math.floor(luma.length * DARKER))] / 255;
}

/** Small enough to read quickly, large enough for a piece's spot. */
const HIGH = 360;

/** Measures spots of a picture of the game, in px of it as high as the
 *  reference screen. */
export function lightMeter(img: HTMLImageElement): (x: number, y: number, w: number, h: number) => number {
  const canvas = document.createElement("canvas");
  const small = { w: Math.round((HIGH * img.naturalWidth) / img.naturalHeight), h: HIGH };
  canvas.width = small.w;
  canvas.height = small.h;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return () => 0;
  ctx.drawImage(img, 0, 0, small.w, small.h);
  const k = HIGH / REF.h;
  return (x, y, w, h) => {
    const [l, t] = [Math.max(0, Math.round(x * k)), Math.max(0, Math.round(y * k))];
    const [r, b] = [Math.min(small.w, Math.round((x + w) * k)), Math.min(small.h, Math.round((y + h) * k))];
    return r > l && b > t ? brightness(ctx.getImageData(l, t, r - l, b - t).data) : 0;
  };
}
