/** A label as it stands alone: its first letter is a capital. */
export const sentence = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

/** "16 h ago", "3 d ago": how old a read is. */
export function ago(unixSeconds: number, now: number): string {
  const s = Math.max(0, now / 1000 - unixSeconds);
  if (s < 90) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 48 * 3600) return `${Math.round(s / 3600)} h ago`;
  return `${Math.round(s / 86400)} d ago`;
}
