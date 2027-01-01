// My Items' Resources page in what its shared parts draw. Two qualities of one
// ore are two things: each amount stands at its quality, never as one sum with
// a range.

import { oreName } from "$lib/ores";
import { fmtN } from "$lib/catalog/model";
import { GOOD_QUALITY, standLine, type ItemWays } from "./itemsView";
import { oreLook } from "./ore";
import { grouped, standText, standsOf } from "./model/owned";
import type { Places } from "./model/places";
import { amountOf, scu, type Material } from "./model/resources";
import type { ItemNode } from "./model/tree";
import type { LinkView, PaneView, RowView, SectionView } from "./view";

const sum = (nodes: ItemNode[]) => nodes.reduce((n, x) => n + amountOf(x), 0);
/** In the material's unit, which its heading says. */
const num = (m: Material, v: number) => (m.bulk ? scu(v) : fmtN(v));
const withUnit = (m: Material, v: number) => (m.bulk ? `${scu(v)} SCU` : `${fmtN(v)} ${v === 1 ? "piece" : "pieces"}`);
const qualities = (m: Material) => [...grouped(m.nodes, (n) => n.item.resource!.quality)].map(([quality, nodes]) => ({ quality, nodes, amount: sum(nodes) })).sort((a, b) => b.quality - a.quality);

export function resourceRow(m: Material, places: Places): RowView {
  const ore = oreLook(m.name, m.bulk);
  const all = qualities(m);
  const rated = m.best > 0;
  return {
    key: m.nodes[0].id,
    title: oreName(m.name),
    hue: ore.hue,
    ore,
    facts: [!rated ? "Has no quality" : all.length === 1 ? "One quality" : `${all.length} qualities`],
    pills: rated ? all.map((q) => ({ name: String(q.quality), value: withUnit(m, q.amount).replace(/ pieces?$/, ""), hue: ore.hue, quality: true, tone: q.quality >= GOOD_QUALITY ? "good" : "" })) : [],
    figure: num(m, m.total),
    label: m.bulk ? "SCU in all" : m.total === 1 ? "piece" : "pieces",
    ...standText(standsOf(m.nodes, places), (s) => sum(s.nodes)),
  };
}

/** `m` is all there is of it, not only what the list shows. */
export function resourcePane(m: Material, places: Places, ways: Pick<ItemWays, "at">, links: LinkView[]): PaneView {
  const ore = oreLook(m.name, m.bulk);
  const all = qualities(m);
  const rated = m.best > 0;
  const unit = m.bulk ? "SCU" : "pieces";
  const sections: SectionView[] = [];
  if (rated)
    sections.push({
      title: "Each quality",
      sum: unit,
      lines: all.map((q) => ({
        name: fmtN(q.quality),
        facts: [...new Set(standsOf(q.nodes, places).map((s) => `${s.spot?.name ?? "In a ship"}${s.area?.kind === "hangar" ? " hangar" : ""}`))],
        value: num(m, q.amount),
        quiet: q.quality < GOOD_QUALITY,
      })),
    });
  sections.push({
    title: "Where",
    sum: unit,
    lines: standsOf(m.nodes, places)
      .map((s) => ({ s, amount: sum(s.nodes) }))
      .sort((a, b) => b.amount - a.amount)
      .map(({ s, amount }) => standLine(s, num(m, amount), ways)),
  });
  return {
    key: m.nodes[0].id,
    title: oreName(m.name),
    hue: ore.hue,
    ore,
    sub: [m.bulk ? "In boxes" : "Picked by hand"],
    figures: [
      { value: rated ? fmtN(m.best) : "None", label: "best quality", good: m.best >= GOOD_QUALITY },
      { value: num(m, m.total), label: m.bulk ? "SCU in all" : "pieces in all" },
      ...(rated ? [{ value: num(m, m.good), label: m.bulk ? `SCU at ${GOOD_QUALITY} or more` : `at ${GOOD_QUALITY} or more` }] : []),
      ...(m.bulk ? [{ value: fmtN(m.units), label: m.units === 1 ? "box" : "boxes" }] : []),
    ],
    qualities: rated ? all.map((q) => ({ quality: q.quality, amount: q.amount, tip: `Quality ${q.quality}, ${withUnit(m, q.amount)}` })) : undefined,
    sections,
    links,
  };
}
