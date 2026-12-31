// An icon and a hue per kind of work.
import { Boxes, CalendarClock, Crosshair, Flag, Fuel, Package, Radio, Recycle, ScrollText, Search, Target, Truck, Wrench, Zap } from "lucide-svelte";

export interface Look {
  icon: typeof Boxes;
  hue: string;
}

const WORK: Record<string, Look> = {
  Mercenary: { icon: Crosshair, hue: "var(--hue-rose)" },
  "Bounty Hunter": { icon: Target, hue: "var(--hue-apricot)" },
  Delivery: { icon: Package, hue: "var(--hue-sky)" },
  Hauling: { icon: Truck, hue: "var(--hue-teal)" },
  Refueling: { icon: Fuel, hue: "var(--hue-sand)" },
  Collection: { icon: Boxes, hue: "var(--hue-teal)" },
  Investigation: { icon: Search, hue: "var(--hue-sky)" },
  Search: { icon: Search, hue: "var(--hue-sky)" },
  Maintenance: { icon: Wrench, hue: "var(--hue-sand)" },
  Salvage: { icon: Recycle, hue: "var(--hue-teal)" },
  Racing: { icon: Flag, hue: "var(--hue-apricot)" },
  Priority: { icon: Zap, hue: "var(--hue-apricot)" },
  Appointment: { icon: CalendarClock, hue: "var(--hue-sky)" },
  "Service Beacons": { icon: Radio, hue: "var(--hue-rose)" },
};
export const lookOf = (work: string): Look => WORK[work] ?? { icon: ScrollText, hue: "var(--hue-sand)" };
