// Ratings from 1 to 10 for ships and their parts. One rule: 5 is the middle
// (median) of what something is compared with, and a point is always the same
// factor, so twice the dps is two points more in every class. A list that
// gains or loses one odd ship moves almost nothing. The steps are rounded from
// how far ships of one class lie apart (game 5.0); they want a look after a
// big rebalance, not after a patch. Pure.

/** The factor one point stands for. */
export const POINT = {
  alpha: 2,
  dps: Math.SQRT2,
  armour: Math.SQRT2,
  shields: Math.SQRT2,
  hull: Math.SQRT2,
  speed: 1.05,
  /** Any figure of a part that is not a gun. */
  part: 1.1,
} as const;

/** With fewer values than this there is no middle worth the name. */
export const MIN_REFERENCE = 8;

type Value = number | null | undefined;
const has = (v: Value): v is number => v != null && Number.isFinite(v) && v > 0;
/** The values that count, sorted: zero and missing ones do not. */
const known = (values: readonly Value[]) => values.filter(has).sort((a, b) => a - b);

/** The value at share `q` of a sorted list, between two when it falls there. */
function quantile(sorted: readonly number[], q: number): number {
  const at = q * (sorted.length - 1);
  const low = sorted[Math.floor(at)];
  return low + (sorted[Math.ceil(at)] - low) * (at % 1);
}

/** The middle of what something is compared with; null when too few count. */
export function middle(values: readonly Value[]): number | null {
  const v = known(values);
  return v.length < MIN_REFERENCE ? null : quantile(v, 0.5);
}

/** 1 to 10 against a middle; null for no value or no middle. */
export function rate(value: Value, mid: number | null, point: number, less = false): number | null {
  if (!has(value) || mid === null) return null;
  const points = Math.log(value / mid) / Math.log(point);
  return Math.min(10, Math.max(1, Math.round(5 + (less ? -points : points))));
}

/** The ends of a bar over many values: the 2nd and the 98th percentile, so
 *  one odd ship does not stretch it. */
export interface Ends {
  low: number;
  high: number;
}
export function ends(values: readonly Value[]): Ends | null {
  const v = known(values);
  return v.length < MIN_REFERENCE ? null : { low: quantile(v, 0.02), high: quantile(v, 0.98) };
}

/** Where a value stands on such a bar, 0 to 1; the same factor is the same
 *  length anywhere on it. */
export function along(value: Value, e: Ends | null): number | null {
  if (!has(value) || !e || e.high <= e.low) return null;
  return Math.min(1, Math.max(0, Math.log(value / e.low) / Math.log(e.high / e.low)));
}
