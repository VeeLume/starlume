import { describe, expect, it } from "vitest";
import { CHECKED, checkedNote } from "./checked";

describe("the note on what is checked", () => {
  it("names the checked setups from the one list", () => {
    expect(checkedNote({ kind: "none" })[0]).toBe("The values are checked against the game on a Golem at 2560x1440.");
    const two = [...CHECKED, { ship: "ARGO_MOLE", name: "MOLE", width: 1920, height: 1080 }];
    expect(checkedNote({ kind: "none" }, two)[0]).toContain("a Golem at 2560x1440 and a MOLE at 1920x1080");
  });

  it("says whether the ship you sit in is checked", () => {
    expect(checkedNote({ kind: "ship", ship: "DRAK_Golem" }).at(-1)).toBe("The ship you sit in now is a checked one.");
    expect(checkedNote({ kind: "ship", ship: "MISC_Prospector" }).at(-1)).toBe("The ship you sit in now is not checked.");
    expect(checkedNote({ kind: "unknown" }).at(-1)).toContain("telemetry");
  });

  it("joins no facts with dots, bars or dashes", () => {
    for (const line of checkedNote({ kind: "unknown" })) expect(line).not.toMatch(/[·•|—–]/);
  });
});
