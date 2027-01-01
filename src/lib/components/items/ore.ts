import { hasHue, oreHue } from "$lib/ores";
import type { Ore } from "./view";

/** What has no colour of its own still looks like a crystal. */
const CRYSTAL = "color-mix(in oklab, var(--hue-teal) 40%, var(--foreground))";
/** A material in the colour it has on every page: a cube when it is in boxes,
 *  a crystal when it is picked up. */
export const oreLook = (name: string, bulk: boolean): Ore => ({ hue: hasHue(name) ? oreHue(name) : CRYSTAL, gem: !bulk });
