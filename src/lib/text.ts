/** A label as it stands alone: its first letter is a capital. */
export const sentence = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);
