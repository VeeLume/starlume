// Where your ship can fill its quantum tank: the stations and outposts it
// still reaches, the nearest first. When there are only a few of them left the
// map brings them up by itself.

import type { Node } from "./atlas";
import type { Voyage } from "./voyage";
import type { Off } from "./yours";

const PADS = ["XS", "S", "M", "L", "XL"];
/** Below so much of the tank, with so few stations left to reach, it is low. */
const LOW = 0.25;
const FEW = 3;

/** Whether a ship finds a pad there. UEX does not know the pads of every
 *  place, nor every ship's: only what it says is too small is out. */
export function fits(pads: string[], need: string | null): boolean {
  const least = need ? PADS.indexOf(need) : -1;
  return least < 0 || !pads.length || pads.some((p) => PADS.indexOf(p) >= least);
}

export interface Tank {
  /** 0 to 1, and how far that goes, Gm. */
  fuel: number | null;
  range: number | null;
}
/** What the tank has once the jump is over. */
export function tankOf(v: Voyage | null): Tank {
  if (!v) return { fuel: null, range: null };
  const { fuel, range, jump } = v;
  if (!jump || range === null) return { fuel, range };
  const left = Math.max(0, range - jump.left);
  return { fuel: fuel === null ? null : range ? (fuel * left) / range : 0, range: left };
}

export interface Pump {
  node: Node;
  off: number;
}
/** The ones within its range, or all of them where nobody knows that. */
export function pumps(all: readonly Node[], pads: (n: Node) => string[], need: string | null, away: (n: Node) => Off, range: number | null): Pump[] {
  return all
    .flatMap((node): Pump[] => {
      const off = fits(pads(node), need) ? away(node) : null;
      return off === null || off === undefined || (range !== null && off > range) ? [] : [{ node, off }];
    })
    .sort((a, b) => a.off - b.off || a.node.name.localeCompare(b.node.name));
}

/** Time to think of it; not at a place that fills it. */
export const isLow = (tank: Tank, reached: Pump[]): boolean => tank.fuel !== null && tank.range !== null && tank.fuel < LOW && reached.length <= FEW && !reached.some((p) => p.off === 0);
