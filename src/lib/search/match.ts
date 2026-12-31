// How Ctrl+K's hits are ranked: the name that says it best first. Pure.

const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase();
export const wordsIn = (query: string) => fold(query).split(/\s+/).filter(Boolean);

/** Every word typed is in it, in any order. */
export function holds(text: string, query: string): boolean {
  const all = fold(text);
  return wordsIn(query).every((w) => all.includes(w));
}

/** The lower the better; null: the name does not say it. */
function distance(name: string, query: string, words: string[]): number | null {
  const n = fold(name);
  if (n === query) return 0;
  if (n.startsWith(query)) return 1;
  const parts = n.split(/[^\p{L}\p{N}]+/u);
  if (words.every((w) => parts.some((p) => p.startsWith(w)))) return 2;
  return words.every((w) => n.includes(w)) ? 3 : null;
}

/** The rows a query means, best first. `also` finds a row by more than its
 *  name; those come after the ones whose name says it. */
export function best<T>(rows: Iterable<T>, query: string, name: (row: T) => string, also?: (row: T) => boolean): T[] {
  const words = wordsIn(query);
  if (!words.length) return [];
  const q = words.join(" ");
  const hits: { row: T; name: string; at: number }[] = [];
  for (const row of rows) {
    const n = name(row);
    const at = distance(n, q, words) ?? (also?.(row) ? 4 : null);
    if (at !== null) hits.push({ row, name: n, at });
  }
  hits.sort((a, b) => a.at - b.at || a.name.length - b.name.length || a.name.localeCompare(b.name));
  return hits.map((h) => h.row);
}

/** Rows that are one thing to whoever searches, in the order they were found. */
export function together<T>(rows: T[], key: (row: T) => string): T[][] {
  return [...Map.groupBy(rows, key).values()];
}
