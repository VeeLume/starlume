// My Items' Ships page in what its shared parts draw.

import { Box, Rocket } from "lucide-svelte";
import { lookOf, shipLook } from "$lib/catalog/look";
import { fmtN, plural } from "$lib/catalog/model";
import { rentalEnd } from "$lib/ownedShips";
import { sentence } from "$lib/text";
import { partWord, type Section, type ShipPart } from "./model/loadout";
import { boxOf, grouped, shipOf, unitsOf } from "./model/owned";
import { UNSPAWNED, type Places } from "./model/places";
import { changedParts, offCount, partCount, shipKind, type OwnedShip } from "./model/ships";
import { isBricked, type ShipNode, type Tree } from "./model/tree";
import { kindOf } from "./model/classify";
import { shipName } from "./itemsView";
import type { LineView, LinkView, PaneView, Pill, RowView, SectionView } from "./view";

const WARN = "var(--warning)";
/** How one got it, by the game's own word. */
const SOURCE: Record<string, [line: string, figure: string]> = { pledge: ["Pledge", "Pledge"], in_game: ["Bought in game", "In game"], rental: ["Rented", "Rental"] };
const partLook = (p: ShipPart["part"]) => lookOf(kindOf(p));
const roleOf = (s: OwnedShip) => s.role || (s.kind === "Other" ? "Ship" : s.kind.replace(/s$/, ""));

export function shipRow(s: OwnedShip): RowView {
  const look = shipLook(s.kind);
  const off = offCount(s);
  const changed = changedParts(s).sort((a, b) => b.part.size - a.part.size);
  const pills: Pill[] = [
    ...(off ? [{ name: `${off} not as saved`, tone: "warn" as const, hue: WARN, tip: "Parts of its saved loadout that are not on it" }] : []),
    ...changed.map((p): Pill => ({ name: p.part.name.replace(/ (Repeater|Cannon|Gatling|Missile)$/, ""), value: p.n > 1 ? fmtN(p.n) : undefined, ...partLook(p.part), tip: `${p.part.name}${p.instead ? ` instead of ${p.instead.name}` : ""}` })),
  ];
  const [source] = SOURCE[s.node.ship.source] ?? [""];
  return {
    key: s.node.id,
    title: s.node.name,
    alike: s.nodes.length > 1 ? s.nodes.length : undefined,
    ...look,
    facts: [roleOf(s), source, s.node.ship.ownership === "rented" && source !== "Rented" ? "Rented" : ""].filter(Boolean),
    pills,
    figure: s.changed ? fmtN(s.changed) : "",
    label: s.changed ? "changed" : "",
    place: s.area ? s.spot!.name : "",
    under: !s.area ? "" : s.on ? `in the ${shipName(s.on.name)}` : s.area.name,
  };
}

export interface ShipWays {
  places: Places;
  tree: Tree;
  roleOf: (n: ShipNode) => string | null;
  pick: (id: string) => void;
  /** An item of yours on its page. */
  item: (id: string) => void;
  /** To the ship in Ships; null while that module is off. */
  build: LinkView | null;
}

const word = (s: Section, p: ShipPart["part"]) => (s === "Other" ? "" : partWord(p));
const partLine = (p: ShipPart): LineView => ({
  ...partLook(p.part),
  name: p.part.name,
  facts: [word(p.section, p.part), p.part.size ? `Size ${p.part.size}` : "", !p.changed ? "" : p.instead ? `instead of ${p.instead.name}` : "added"],
  value: fmtN(p.n),
});

export function shipPane(s: OwnedShip, ways: ShipWays): PaneView {
  const look = shipLook(s.kind);
  const { ship } = s.node;
  const sections: SectionView[] = [];

  if (s.off?.length)
    sections.push({
      title: "Not as saved",
      sum: "missing",
      lines: s.off.map((d): LineView => {
        // Where one like it is instead.
        const near = d.ship ? undefined : (ways.tree.byKind.get(d.saved.guid) ?? []).find((n) => !isBricked(n) && shipOf(n) !== s.node);
        const other = near && shipOf(near);
        const at = near && ways.places.of(near);
        return {
          icon: d.ship ? Rocket : partLook(d.saved).icon,
          hue: WARN,
          name: d.saved.name,
          facts: [d.ship ? "not on board" : d.fitted ? `${d.fitted.name} is fitted` : "", other ? `one on the ${shipName(other.name)}` : at ? `one at ${at.spot.name}` : ""],
          value: fmtN(d.n),
          tone: "warn",
        };
      }),
    });
  if (s.aboard.length)
    sections.push({
      title: "On board",
      sum: plural(s.aboard.length, "vehicle"),
      lines: s.aboard.map((a) => ({ ...shipLook(shipKind(a.ship.kind, ways.roleOf(a))), name: a.name, facts: [ways.roleOf(a)?.split(" / ")[0] ?? ""], press: () => ways.pick(a.id) })),
    });
  const changed = changedParts(s);
  const same = s.parts.filter((p) => !p.changed);
  /** Where nothing on it can be read, its parts are those of its saved loadout. */
  const parts = (n: number) => (ship.fitted.length ? fmtN(n) : `${fmtN(n)} as saved`);
  if (changed.length) sections.push({ title: "Parts you changed", sum: parts(s.changed), lines: changed.map(partLine) });
  if (s.stored.length)
    sections.push({
      title: "Stored on board",
      sum: fmtN(unitsOf(s.stored)),
      lines: [...grouped(s.stored, (n) => `${n.item.resource?.name ?? n.name}|${boxOf(n)}`).values()]
        .sort((a, b) => a[0].name.localeCompare(b[0].name))
        .map(([n, ...more]) => {
          const box = boxOf(n);
          return { ...(n.item.resource ? { icon: Box, hue: "var(--hue-sand)" } : lookOf(kindOf(n.item.kind))), name: n.item.resource?.name ?? n.name, facts: [box === s.node.name ? "" : box], value: fmtN(unitsOf([n, ...more])), press: n.item.resource ? undefined : () => ways.item(n.id) };
        }),
    });
  if (same.length) sections.push({ title: changed.length ? "Parts it came with" : "Parts, all as it came", sum: parts(same.reduce((n, p) => n + p.n, 0)), lines: same.map(partLine) });
  if (!s.parts.length) sections.push({ title: "Parts", lines: [{ name: !s.spot ? "It was replaced, nothing is left to read" : s.spot.id === UNSPAWNED.id ? "Nothing to read until you spawn it once" : "It has no parts to change", quiet: true }] });

  const links: LinkView[] = ways.build ? [ways.build] : [];
  if (s.spot && s.area) links.push({ label: `What else is ${s.spot.areas[0].kind === "carried" ? "on you" : `at ${s.spot.name}`}`, href: `/items?${new URLSearchParams({ at: s.spot.id, kind: "all" })}` });
  const [line, figure] = SOURCE[ship.source] ?? ["", ""];
  return {
    key: s.node.id,
    title: s.node.name,
    ...look,
    sub: [
      roleOf(s),
      s.on ? `In the ${shipName(s.on.name)}` : s.area ? `${s.spot!.name} ${s.area.name.toLowerCase()}`.trim() : sentence(s.spot?.name ?? "Bricked"),
      ship.rental_expiry ? `Rented until ${rentalEnd(ship.rental_expiry)}` : ship.ownership === "rented" && line !== "Rented" ? "Rented" : "",
    ].filter(Boolean),
    figures: [
      { value: fmtN(partCount(s)), label: "parts" },
      { value: fmtN(s.changed), label: "changed" },
      ...(figure ? [{ value: figure, label: "how you got it" }] : []),
      s.aboard.length ? { value: fmtN(s.aboard.length), label: "on board" } : s.nodes.length > 1 ? { value: fmtN(s.nodes.length), label: "alike" } : { value: `S${ship.kind.size}`, label: "hangar size" },
    ],
    sections,
    links,
  };
}
