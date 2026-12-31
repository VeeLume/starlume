// What a layer puts on the map: a mark on a place, and for a trip the way
// between its stops. The places come resolved to nodes, so a layer needs to
// know nothing of the map and the map nothing of the module behind it.

import { way, type Atlas, type Node } from "./atlas";
import { service } from "./services";

export type LayerId = "you" | "trip" | "contract" | "plan" | "items" | "service" | "refuel" | "ore" | "trail" | "floors" | "loot";

export interface Mark {
  layer: LayerId;
  /** Which stop of the trip. */
  stop?: number;
  /** How many of it. */
  count?: number;
  /** How much of it, 0 to 1. */
  share?: number;
  /** Instead of the layer's own. */
  icon?: string;
}

/** A layer's mark. Icons are lucide's, 24-unit strokes. */
export const LAYER: Record<LayerId, { hue: string; icon: string }> = {
  /** Contracts, plans and stored items in one: these places glow. */
  you: { hue: "--primary", icon: "M12 3l1.9 5.8a2 2 0 0 0 1.3 1.3L21 12l-5.8 1.9a2 2 0 0 0-1.3 1.3L12 21l-1.9-5.8a2 2 0 0 0-1.3-1.3L3 12l5.8-1.9a2 2 0 0 0 1.3-1.3z" },
  contract: { hue: "--primary", icon: "M9 2h6v4H9zM15 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2M9 12h6M9 16h6" },
  plan: { hue: "--hue-apricot", icon: "m3 17 2 2 4-4M3 7l2 2 4-4M13 6h8M13 12h8M13 18h8" },
  trip: {
    hue: "--primary",
    icon: "M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15M6 16a3 3 0 1 0 0 6 3 3 0 0 0 0-6M18 2a3 3 0 1 0 0 6 3 3 0 0 0 0-6",
  },
  items: { hue: "--hue-teal", icon: "M21 8 12 3 3 8v8l9 5 9-5zM3 8l9 5 9-5M12 13v8" },
  /** Its marks show what the service is (`services`). */
  service: {
    hue: "--hue-apricot",
    icon: "M15 21v-5a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v5M4 10v9a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-9M2 7l2.5-4h15L22 7v1.5a2.5 2.5 0 0 1-5 0 2.5 2.5 0 0 1-5 0 2.5 2.5 0 0 1-5 0 2.5 2.5 0 0 1-5 0z",
  },
  refuel: { hue: "--hue-apricot", icon: service("refuel").icon },
  ore: {
    hue: "--hue-teal",
    icon: "M14.5 12.5 6.6 20.4a1 1 0 1 1-3-3l7.9-7.9M15.7 4.3A12.5 12.5 0 0 0 5.5 3M17.7 3.7l2.6 2.6-6 6-2.6-2.6zM19.7 8.3A12.5 12.5 0 0 1 21 18.5",
  },
  trail: { hue: "--hue-rose", icon: "M4 16v-2.38C4 11.5 2.97 10.5 3 8c.03-2.72 1.49-6 4.5-6C9.37 2 10 3.8 10 5.5c0 3.11-2 5.66-2 8.68V16a2 2 0 1 1-4 0ZM20 20v-2.38c0-2.12 1.03-3.12 1-5.62-.03-2.72-1.49-6-4.5-6C14.63 6 14 7.8 14 9.5c0 3.11 2 5.66 2 8.68V20a2 2 0 1 0 4 0ZM16 17h4M4 13h4" },
  floors: { hue: "--hue-sky", icon: "m12 2 10 5-10 5L2 7ZM2 12l10 5 10-5M2 17l10 5 10-5" },
  /** The places another page asked for; not in the legend. */
  loot: {
    hue: "--hue-apricot",
    icon: "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73zM12 22V12M3.29 7 12 12l8.71-5M7.5 4.27l9 5.15",
  },
};

/** One stop of a trip, where the map knows the place. */
export interface Stop {
  node: Node | null;
  name: string;
  /** What to do there. */
  what: string;
  /** Flown to get here; `null` where the trip does not say. */
  gm: number | null;
}

/** The trip's legs in one system, through the gateways where it leaves it.
 *  Places the map does not know are flown past. */
export function legsIn(atlas: Atlas, system: string, stops: (Node | null)[]): [Node, Node][] {
  const known = stops.filter((n): n is Node => !!n);
  return known.slice(1).flatMap((to, i) => {
    const on = way(atlas, known[i], to)?.stops ?? [];
    return on.slice(1).flatMap((b, j): [Node, Node][] => (on[j].system === system && b.system === system && on[j] !== b ? [[on[j], b]] : []));
  });
}

/** How a trip gets from stop to stop. A plan does not always say how far a
 *  leg is; the map knows, where it knows both ends. */
export function flown(atlas: Atlas, stops: (Stop & { crosses: boolean })[]): { stops: Stop[]; jumps: number } {
  let jumps = 0;
  const out = stops.map(({ crosses, ...s }, i): Stop => {
    const was = i ? stops[i - 1].node : null;
    const on = was && s.node ? (was === s.node ? { stops: [], gm: 0 } : way(atlas, was, s.node)) : null;
    jumps += on ? on.stops.filter((n, j) => j > 0 && n.system !== on.stops[j - 1].system).length : crosses ? 1 : 0;
    return { ...s, gm: s.gm ?? on?.gm ?? null };
  });
  return { stops: out, jumps };
}
