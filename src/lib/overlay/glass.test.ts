import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync("src/lib/overlay/glass.css", "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

describe("the overlay's shared styles", () => {
  // They apply to every page once the Overlay page was open: as `.ov` they
  // squashed the Session Log's overview, which had a class of that name.
  it("start every rule with a class of their own", () => {
    const rules = [...css.matchAll(/([^{}]+)\{/g)].flatMap((m) => m[1].split(",")).map((s) => s.trim());
    expect(rules.length).toBeGreaterThan(10);
    expect(rules.filter((s) => !/^\.ov-[a-z]/.test(s))).toEqual([]);
  });
});
