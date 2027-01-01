// What the ores and the gems mined by hand are called and the colour each has,
// the same one on every page that shows a material. The colours are mixed from
// the kit's hues, near what the thing looks like. Green, amber and red stay
// out of it: they say how good something is.

const mix = (a: string, share: number, b: string) => `color-mix(in oklab, var(--${a}) ${share}%, var(--${b}))`;
const [SAND, APRICOT, ROSE, TEAL, SKY] = ["hue-sand", "hue-apricot", "hue-rose", "hue-teal", "hue-sky"];
const [LIGHT, GREY, DARK] = ["foreground", "muted-foreground", "background"];

const HUES: Record<string, string> = {
  Agricium: "var(--hue-teal)",
  Aluminum: mix(SKY, 45, LIGHT),
  Aphorite: mix(ROSE, 50, SKY),
  Aslarite: mix(ROSE, 45, SKY),
  Beryl: mix(TEAL, 50, SKY),
  Bexalite: mix(APRICOT, 50, ROSE),
  Beradom: mix(SKY, 60, LIGHT),
  Borase: mix(SAND, 50, LIGHT),
  Carinite: mix(ROSE, 60, APRICOT),
  "Carinite (Pure)": mix(ROSE, 60, APRICOT),
  Copper: "var(--hue-apricot)",
  Corundum: "var(--hue-rose)",
  Dolivine: mix(TEAL, 60, SAND),
  Feynmaline: mix(TEAL, 30, SKY),
  Glacosite: mix(SKY, 50, LIGHT),
  Gold: "var(--hue-sand)",
  Hadanite: "var(--hue-rose)",
  Hephaestanite: mix(APRICOT, 65, DARK),
  Ice: mix(SKY, 30, LIGHT),
  Iron: mix(APRICOT, 40, GREY),
  Janalite: mix(SAND, 70, LIGHT),
  Laranite: mix(ROSE, 65, SKY),
  Lindinium: mix(SKY, 70, TEAL),
  Ouratite: mix(SAND, 50, APRICOT),
  "Pressurized Ice": mix(TEAL, 40, LIGHT),
  Quantainium: mix(TEAL, 45, SAND),
  Quartz: mix(ROSE, 40, LIGHT),
  Riccite: "var(--hue-sky)",
  Sadaryx: mix(SKY, 60, ROSE),
  Savrilium: mix(ROSE, 80, SKY),
  Silicon: mix(SKY, 45, GREY),
  Stileron: mix(TEAL, 60, LIGHT),
  Taranite: mix(SAND, 70, TEAL),
  Tin: mix(GREY, 60, LIGHT),
  Titanium: mix(SKY, 65, GREY),
  Torite: mix(APRICOT, 40, SAND),
  Tungsten: mix(GREY, 65, SAND),
};

/** "Raw Ouratite" and "Agricium (Ore)" read as the rock's ore: "Ouratite". */
export function oreName(element: string): string {
  return element.replace(/^Raw\s+/i, "").replace(/\s*\((Ore|Raw|R)\)$/i, "");
}

/** It has a colour of its own. */
export const hasHue = (name: string): boolean => oreName(name) in HUES;
/** An ore's colour by any of its names ("Raw Ice", "Gold (Ore)"). */
export const oreHue = (name: string): string => HUES[oreName(name)] ?? "var(--muted-foreground)";
