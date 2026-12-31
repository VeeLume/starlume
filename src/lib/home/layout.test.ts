import { describe, expect, it } from "vitest";
import { toArrangement, toPrefs, type CardSlot } from "./layout";

const cards: CardSlot[] = [
  { key: "shell:a", sizes: ["4x2", "2x2"] },
  { key: "m:b", sizes: ["1x2", "2x2"] },
  { key: "n:c", sizes: ["2x1"] },
];

describe("toArrangement", () => {
  it("is the usual arrangement while nothing is saved", () => {
    expect(toArrangement([], cards)).toBeNull();
  });

  it("gives a layout from before cards had sizes the usual ones", () => {
    const saved = [
      { id: "m:b", visible: false },
      { id: "shell:a", visible: true, size: null },
    ];
    expect(toArrangement(saved, cards)).toEqual([
      { key: "m:b", size: "1x2", hidden: true },
      { key: "shell:a", size: "4x2" },
    ]);
  });

  it("keeps a saved size, and replaces one the card no longer has", () => {
    const saved = [
      { id: "m:b", visible: true, size: "2x2" },
      { id: "n:c", visible: true, size: "4x4" },
    ];
    expect(toArrangement(saved, cards)).toEqual([
      { key: "m:b", size: "2x2" },
      { key: "n:c", size: "2x1" },
    ]);
  });

  it("leaves out cards whose module is off", () => {
    expect(toArrangement([{ id: "x:gone", visible: true }], cards)).toEqual([]);
  });
});

describe("toPrefs", () => {
  it("saves order, size and what is hidden", () => {
    expect(
      toPrefs(
        [
          { key: "m:b", size: "2x2" },
          { key: "shell:a", size: "4x2", hidden: true },
        ],
        [],
      ),
    ).toEqual([
      { id: "m:b", visible: true, size: "2x2" },
      { id: "shell:a", visible: false, size: "4x2" },
    ]);
  });

  it("keeps a disabled module's card after the one it followed", () => {
    const previous = [
      { id: "shell:a", visible: true },
      { id: "x:gone", visible: false, size: "1x1" },
      { id: "m:b", visible: true },
    ];
    const next = toPrefs(
      [
        { key: "m:b", size: "1x2" },
        { key: "shell:a", size: "4x2" },
      ],
      previous,
    );
    expect(next.map((p) => p.id)).toEqual(["m:b", "shell:a", "x:gone"]);
    expect(next[2]).toEqual({ id: "x:gone", visible: false, size: "1x1" });
  });

  it("forgets everything when the usual arrangement is asked for", () => {
    expect(toPrefs(null, [{ id: "x:gone", visible: false }])).toEqual([]);
  });
});
