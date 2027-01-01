// What a hit does to a ship, as the game counts it (Firefly notes "Ship damage
// model" and "Projectile hit on a ship", client 4.10): the shields cancel part
// of a hit and take their share of the rest; a hit at or below the armour's
// deflection does nothing; above it the hull takes its share, held back the
// more armour is left. Pure.

import type { FleetShipView, ShipPageView, SlotView } from "$lib/bindings";

/** What a ship fights and holds out with. */
export type Figures = Pick<
  FleetShipView,
  "shieldHealth" | "shieldResistance" | "shieldAbsorption" | "armorHealth" | "deflection" | "hullDamage" | "durability" | "vitalHealth" | "navSpeed" | "dimensions"
> & { guns: Gun[] };
export type Gun = Pick<FleetShipView["guns"][number], "item" | "name" | "size" | "count" | "turret" | "shot" | "window">;

/** Ballistic or energy; distortion does nothing to a hull. */
export type Kind = "physical" | "energy";
export const KINDS: Kind[] = ["physical", "energy"];
export const KIND_NAME: Record<Kind, string> = { physical: "Ballistic", energy: "Energy" };

/** Full armour keeps this much of a hit off the hull (the client's
 *  `v_armor_max_effectiveness`). */
const ARMOUR_KEEPS = 0.75;

/** Ballistic and energy count the same. */
const both = (physical: number, energy: number) => Math.sqrt(physical * energy);

/** Damage of one kind until the ship is lost, its shields down; what the
 *  armour deflects is not counted. */
export function hullNeeds(f: Figures, kind: Kind): number {
  const vital = f.vitalHealth;
  const wears = f.durability?.[kind] ?? 1;
  const takes = f.hullDamage?.[kind] ?? 1;
  if (!f.armorHealth || !wears || !takes) return vital;
  const wornOut = f.armorHealth / wears;
  const through = takes * wornOut * (1 - ARMOUR_KEEPS / 2);
  if (through <= vital) return wornOut + vital - through;
  // The hull goes before the armour does.
  const a = (takes * ARMOUR_KEEPS) / (2 * wornOut);
  const b = takes * (1 - ARMOUR_KEEPS);
  return (Math.sqrt(b * b + 4 * a * vital) - b) / (2 * a);
}

/** Damage of one kind until the shields are down. */
export function shieldNeeds(f: Figures, kind: Kind): number {
  const through = (1 - (f.shieldResistance?.[kind] ?? 0)) * (f.shieldAbsorption?.[kind] ?? 1);
  return through > 0 ? f.shieldHealth / through : Infinity;
}

/** What the armour costs an attacker on top of the hull's own HP. */
export const armourSoaks = (f: Figures) => Math.max(0, both(hullNeeds(f, "physical"), hullNeeds(f, "energy")) - f.vitalHealth);
export const shieldsSoak = (f: Figures) => both(shieldNeeds(f, "physical"), shieldNeeds(f, "energy"));

/** How large a target it is, m²: the mean of the three sides of its box. */
export const targetArea = (d: readonly [number, number, number]) => (d[0] * d[1] + d[0] * d[2] + d[1] * d[2]) / 3;

/** The kind a gun does most of its damage in. */
export const kindOf = (shot: Gun["shot"]): Kind | null => (shot.physical <= 0 && shot.energy <= 0 ? null : shot.physical >= shot.energy ? "physical" : "energy");
/** One shot's damage to a hull. */
export const shotOf = (shot: Gun["shot"]) => Math.max(shot.physical, shot.energy);

/** A shot gets past the ship's armour. */
export const damages = (shot: Gun["shot"], f: Pick<Figures, "deflection">) => KINDS.some((k) => shot[k] > (f.deflection?.[k] ?? 0));

/** A gun's damage a second in one kind, over the first half minute. */
export function dpsOf(g: Gun, kind: Kind): number {
  const all = g.shot.physical + g.shot.energy + g.shot.distortion;
  return all > 0 ? (g.window * g.shot[kind]) / all : 0;
}

/** How long these guns take with every shot a hit: the shields, and then the
 *  hull with the guns whose shots get past the armour. Null: never. The
 *  shields' regeneration is not in it. */
export function timesAgainst(guns: readonly Gun[], f: Figures): { shields: number | null; hull: number | null } {
  /** Each kind brings its share of what is needed every second. */
  const time = (list: readonly Gun[], needs: (k: Kind) => number) => {
    const share = KINDS.reduce((n, k) => n + list.reduce((d, g) => d + dpsOf(g, k), 0) / needs(k), 0);
    return share > 0 ? 1 / share : null;
  };
  return {
    shields: f.shieldHealth ? time(guns, (k) => shieldNeeds(f, k)) : 0,
    hull: time(
      guns.filter((g) => damages(g.shot, f)),
      (k) => hullNeeds(f, k),
    ),
  };
}

/** The slots with what stands above them; whether one is part of a turret. */
function* withTurret(slots: readonly SlotView[], turret = false): Generator<[SlotView, boolean]> {
  for (const s of slots) {
    const t = turret || s.system === "turrets";
    yield [s, t];
    yield* withTurret(s.children, t);
  }
}

/** The ports that hold this gun, at the pilot's or in the turrets. */
export function portsOf(page: ShipPageView, gun: Pick<Gun, "item" | "turret">): string[][] {
  const guns = new Set(page.guns.map((g) => g.path));
  return [...withTurret(page.slots)].filter(([s, t]) => s.item === gun.item && t === gun.turret && s.editable && guns.has(s.path.join("/"))).map(([s]) => s.path);
}

/** The same figures of a ship as it is fitted on the Build page. */
export function figuresOfPage(page: ShipPageView): Figures {
  const by = new Map([...withTurret(page.slots)].map(([s, t]) => [s.path.join("/"), { s, t }]));
  const guns: Gun[] = [];
  for (const g of page.guns) {
    const at = by.get(g.path);
    if (!at?.s.item) continue;
    const { s, t } = at;
    const same = guns.find((x) => x.item === s.item && x.turret === t);
    if (same) {
      same.count++;
      same.window += g.window ?? 0;
      continue;
    }
    const stat = (key: string) => s.stats.find((x) => x.key === key)?.value ?? 0;
    guns.push({
      item: s.item!,
      name: s.name ?? "",
      size: s.size,
      count: 1,
      turret: t,
      shot: { physical: stat("dmgPhysical"), energy: stat("dmgEnergy"), distortion: stat("dmgDistortion") },
      window: g.window ?? 0,
    });
  }
  const { summary: s } = page;
  const sh = s.shield;
  const at = (r: NonNullable<typeof sh>["resistance"], share: number) => {
    if (!r) return null;
    const f = ([min, max]: [number, number]) => min + (max - min) * share;
    return { physical: f(r.physical), energy: f(r.energy), distortion: f(r.distortion) };
  };
  return {
    guns: guns.sort((a, b) => Number(a.turret) - Number(b.turret)),
    shieldHealth: s.shieldHealth ?? 0,
    shieldResistance: sh ? at(sh.resistance, sh.ratio) : null,
    shieldAbsorption: sh ? at(sh.absorption, 1) : null,
    armorHealth: s.armor?.health ?? 0,
    deflection: s.armor?.deflection ?? null,
    hullDamage: s.armor?.hullDamage ?? null,
    durability: s.armor?.durability ?? null,
    vitalHealth: s.hull.parts.reduce((n, p) => n + (p.vital ? p.hp : 0), 0),
    navSpeed: s.flight?.navSpeed ?? null,
    dimensions: s.hull.dimensions,
  };
}
