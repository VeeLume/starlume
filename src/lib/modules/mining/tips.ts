// The hover cards of a laser and a module (hovercard.svelte.ts), the same
// wherever one stands on a ship.

import type { MiningLaserView, MiningModuleView } from "$lib/bindings";
import { fxOf, int, laserShort, moduleShort } from "./format";
import type { TipPart } from "./hovercard.svelte";

const NOT_SAVED = "Not as saved";

/** `power`: what it has as crafted; else its own. */
export const laserTip = (laser: MiningLaserView, power = laser.power, changed = false): TipPart => ({
  title: laserShort(laser.name),
  detail: `Size ${laser.size}`,
  facts: [
    { label: "Power", value: int(power) },
    ...(laser.optimalRangeM !== null ? [{ label: "Full power to", value: `${laser.optimalRangeM.toFixed(0)} m` }] : []),
  ],
  fx: fxOf(laser.modifiers),
  note: changed ? NOT_SAVED : undefined,
});

export const moduleTip = (m: MiningModuleView, changed = false): TipPart => ({
  title: moduleShort(m.name),
  detail: m.active ? "Switched on by hand" : "Always on",
  facts: m.active && m.uses !== null && m.durationS !== null ? [{ label: "Uses", value: `${m.uses} × ${Math.round(m.durationS)} s` }] : [],
  fx: fxOf(m.modifiers, m.powerMultiplier),
  note: changed ? NOT_SAVED : undefined,
});
