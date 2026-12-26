// What one flies to a place for: its services and its shops, named after the
// errand and not after the shop. Icons are lucide's, 24-unit strokes.

import type { Service, StarServicesView } from "$lib/bindings";

const KIND: Record<Service, { name: string; icon: string; shop: boolean }> = {
  refuel: {
    name: "Refuel",
    shop: false,
    icon: "M3 22h12M4 9h10M14 22V4a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v18M14 13h2a2 2 0 0 1 2 2v2a2 2 0 0 0 4 0V9.83a2 2 0 0 0-.59-1.42L18 5",
  },
  repair: {
    name: "Repair",
    shop: false,
    icon: "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z",
  },
  clinic: { name: "Clinic", shop: false, icon: "M11 2a2 2 0 0 0-2 2v5H4a2 2 0 0 0-2 2v2a2 2 0 0 0 2 2h5v5a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2v-5h5a2 2 0 0 0 2-2v-2a2 2 0 0 0-2-2h-5V4a2 2 0 0 0-2-2z" },
  refinery: { name: "Refinery", shop: false, icon: "M2 20a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8l-7 5V8l-7 5V4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2ZM17 18h1M12 18h1M7 18h1" },
  cargo: { name: "Cargo loading", shop: false, icon: "M22 7.7 12 2 2 7.7v8.6L12 22l10-5.7zM2 7.7 12 13.4 22 7.7M12 22v-8.6" },
  trade: { name: "Commodities", shop: true, icon: "M8 3 4 7l4 4M4 7h16M16 21l4-4-4-4M20 17H4" },
  buyShips: {
    name: "Buy ships",
    shop: true,
    icon: "M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09zM12 15l-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2zM9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5",
  },
  rentShips: { name: "Rent ships", shop: true, icon: "M2.6 17.4A2 2 0 0 0 2 18.8V21a1 1 0 0 0 1 1h3v-3h3v-3h1.2l3-3A6.5 6.5 0 1 0 9.6 10.4zM16.5 7.5h.01" },
  shipParts: {
    name: "Ship parts",
    shop: true,
    icon: "M12 20v2M12 2v2M17 20v2M17 2v2M2 12h2M2 17h2M2 7h2M20 12h2M20 17h2M20 7h2M7 20v2M7 2v2M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2M9 8h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1",
  },
  shipWeapons: { name: "Ship weapons", shop: true, icon: "M22 12h-4M6 12H2M12 6V2M12 22v-4M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20" },
  miningGear: { name: "Mining gear", shop: true, icon: "M14.5 12.5 6.6 20.4a1 1 0 1 1-3-3l7.9-7.9M15.7 4.3A12.5 12.5 0 0 0 5.5 3M17.7 3.7l2.6 2.6-6 6-2.6-2.6zM19.7 8.3A12.5 12.5 0 0 1 21 18.5" },
  weapons: { name: "Weapons", shop: true, icon: "m14.5 12.5-8 8a2.12 2.12 0 1 1-3-3l8-8M16 16l6-6M8 8l6-6M9 7l8 8M21 11l-8-8" },
  armor: {
    name: "Armor",
    shop: true,
    icon: "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z",
  },
  clothing: {
    name: "Clothing",
    shop: true,
    icon: "M20.38 3.46 16 2a4 4 0 0 1-8 0L3.62 3.46a2 2 0 0 0-1.34 2.23l.58 3.47a1 1 0 0 0 .99.84H6v10c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V10h2.15a1 1 0 0 0 .99-.84l.58-3.47a2 2 0 0 0-1.34-2.23z",
  },
  medicine: { name: "Medicine", shop: true, icon: "m10.5 20.5 10-10a4.95 4.95 0 1 0-7-7l-10 10a4.95 4.95 0 1 0 7 7ZM8.5 8.5l7 7" },
  food: { name: "Food and drinks", shop: true, icon: "M3 2v7c0 1.1.9 2 2 2h4a2 2 0 0 0 2-2V2M7 2v20M21 15V2a5 5 0 0 0-5 5v6c0 1.1.9 2 2 2h3Zm0 0v7" },
};

export const SERVICES = Object.keys(KIND) as Service[];
export const service = (s: Service) => KIND[s];

/** What nobody plans a flight for; the hover card leaves it to the panel. */
const SMALL: readonly Service[] = ["clothing", "medicine", "food"];
export function inShort(all: Service[]): Service[] {
  const main = all.filter((s) => !SMALL.includes(s));
  return main.length ? main : all;
}

/** What a place has without a shop to it, and who sells the rest. */
export interface Offer {
  /** The landing pads, "S to XL"; empty when nobody says. */
  pads: string;
  has: Service[];
  shops: { kind: Service; names: string[] }[];
}
export function offerOf(all: Service[], about: StarServicesView | null): Offer {
  const shops = SERVICES.map((kind) => ({ kind, names: (about?.shops ?? []).filter((s) => s.sells.includes(kind)).map((s) => s.name) })).filter((s) => s.names.length);
  return { pads: padsOf(about), has: all.filter((s) => !shops.some((x) => x.kind === s)), shops };
}

/** "S to XL", or the only size. */
export const padsOf = (about: StarServicesView | null): string => {
  const pads = about?.pads ?? [];
  return pads.length > 1 ? `${pads[0]} to ${pads.at(-1)}` : (pads[0] ?? "");
};
