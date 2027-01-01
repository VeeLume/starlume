// What My Items' three pages give their shared parts to draw: a row of the
// list, and the picked thing beside it.

import type { PaneFigure } from "$lib/components/browse/DetailPane.svelte";

/** A material as it looks: a cube of ore, or a crystal. */
export interface Ore {
  hue: string;
  gem: boolean;
}
export type Tone = "good" | "bad" | "warn" | "";

export interface Pill {
  name: string;
  /** After the name: a count, or what it became. */
  value?: string;
  icon?: unknown;
  hue?: string;
  /** What the value is, good or bad. */
  tone?: Tone;
  /** Only its outline: you have none of it. */
  hollow?: boolean;
  /** Of a quality: the name is what counts. */
  quality?: boolean;
  tip?: string;
}
export interface RowView {
  key: string;
  title: string;
  /** Beside the title: several alike. */
  alike?: number;
  icon?: unknown;
  hue: string;
  ore?: Ore;
  facts: string[];
  pills: Pill[];
  figure: string;
  /** What the figure is. */
  label: string;
  tone?: Tone;
  place: string;
  under: string;
}
export interface GroupView {
  label: string;
  count: number;
  rows: RowView[];
  more?: { label: string; press: () => void };
}

export interface LineView {
  icon?: unknown;
  hue?: string;
  ore?: Ore;
  name: string;
  facts?: string[];
  value?: string;
  tone?: Tone;
  /** You have none, or it is only there for the whole picture. */
  quiet?: boolean;
  press?: () => void;
}
export interface SectionView {
  title: string;
  /** What the values are, or their sum. */
  sum?: string;
  lines: LineView[];
  link?: LinkView;
}
export interface LinkView {
  label: string;
  href?: string;
  press?: () => void;
  /** Why it leads nowhere. */
  off?: string;
}
export interface PaneView {
  key: string;
  title: string;
  icon?: unknown;
  hue: string;
  ore?: Ore;
  sub: string[];
  figures: PaneFigure[];
  /** How much there is at each quality. */
  qualities?: { quality: number; amount: number; tip: string }[];
  sections: SectionView[];
  links: LinkView[];
}

/** How many of these pills a row has room for, in px at the usual text size:
 *  the first always, `most` at most. */
export function pillsThatFit(pills: Pill[], room: number, most = 4): number {
  let used = 0;
  let n = 0;
  for (const p of pills.slice(0, most)) {
    used += (p.name.length + (p.value ?? "").length) * 6.4 + (p.icon ? 39 : 20) + (p.value ? 6 : 0);
    if (n && used > room - (n + 1 < pills.length ? 26 : 0)) break;
    n++;
  }
  return n;
}
