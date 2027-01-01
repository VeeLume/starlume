import { describe, expect, it } from "vitest";
import type { CandidateView, ShipPageView, SlotView } from "$lib/bindings";
import { getting, inOrder, judge, shortlist, topicsOf, valueOf, type Option, type Topic } from "./checkup";

const slot = (path: string, system: string, itemType: string | null, item: string, children: SlotView[] = []) =>
  ({ path: path.split("/"), system, itemType, item, name: item, maxSize: 3, size: 3, editable: true, stats: [], children }) as unknown as SlotView;
const part = (item: string, more: Partial<CandidateView> = {}, stats: Record<string, number> = {}) =>
  ({ item, name: item, itemType: "WeaponGun", owned: null, shops: [], market: [], impact: {}, stats: Object.entries(stats).map(([key, value]) => ({ key, value })), ...more }) as unknown as CandidateView;
const shop = (price: number) => ({ terminal: "A", place: "Area 18 · ArcCorp", price, updated: 0 });
const topic = (kind: Topic["kind"]): Topic => ({ key: kind, kind, label: kind, size: 3, ports: [["a"]], from: slot("a", "x", null, "old"), names: ["old"] });
const option = (item: string, value: number, more: Partial<Option> = {}): Option => ({ part: part(item), value, got: { from: "shops", cost: 1, place: "", have: 0 }, ...more });

describe("check-up", () => {
  it("keeps the pilot's guns and the turrets' apart and leaves out what does not shoot", () => {
    const page = {
      guns: [{ path: "nose" }, { path: "turret/l" }, { path: "turret/r" }],
      slots: [slot("nose", "weapons", "WeaponGun", "a"), slot("salvage", "weapons", "WeaponGun", "s"), slot("turret", "turrets", "Turret", "t", [slot("turret/l", "weapons", "WeaponGun", "b"), slot("turret/r", "weapons", "WeaponGun", "b")]), slot("sh", "shields", "Shield", "c")],
    } as unknown as ShipPageView;
    expect(topicsOf(page).map((t) => [t.kind, t.ports.length, t.from?.item])).toEqual([["pilot", 1, "a"], ["turrets", 2, "b"], ["shields", 1, "c"]]);
  });
  it("gets a part from what you hold, then pays for the rest", () => {
    const c = part("x", { owned: [{ place: "Orison", count: 1 }], shops: [shop(100)] } as Partial<CandidateView>);
    expect(getting(c, 1, ["shops", "held"], () => false)).toMatchObject({ from: "held", cost: null });
    expect(getting(c, 3, ["shops", "held"], () => false)).toMatchObject({ from: "shops", cost: 200, have: 1, place: "Area 18" });
    expect(getting(c, 3, ["held"], () => false)).toBeNull();
    expect(getting(c, 3, ["craft"], () => true)?.from).toBe("craft");
  });
  it("tries the guns that are easy to hit with, unless there are none", () => {
    const fast = part("fast", {}, { dps: 10, speed: 1200, range: 2000, dmgEnergy: 5 });
    const slow = part("slow", {}, { dps: 90, speed: 500, range: 2000, dmgEnergy: 5 });
    expect(shortlist([fast, slow], [])).toEqual([fast]);
    expect(shortlist([slow], [])).toEqual([slow]);
  });
  it("says first only for what the purpose is about, and nothing for a small gain", () => {
    expect(judge(topic("pilot"), "all", 100, [option("a", 120), option("b", 200)])).toMatchObject({ level: "first", to: { part: { item: "b" } } });
    expect(judge(topic("pilot"), "travel", 100, [option("b", 200)]).level).toBe("optional");
    expect(judge(topic("pilot"), "all", 100, [option("b", 105)])).toMatchObject({ level: "good", to: null });
    expect(judge(topic("quantum"), "travel", 200, [option("b", 100), option("c", 190)])).toMatchObject({ level: "first", to: { value: 100 } });
  });
  it("ranks a gun by what it can damage too", () => {
    const a = option("much", 300, { rank: 30 });
    const b = option("useful", 200, { rank: 180 });
    expect(judge(topic("pilot"), "all", 100, [a, b], 90).to?.part.item).toBe("useful");
  });
  it("leaves a cool ship's coolers alone and changes those of a hot one first", () => {
    expect(judge(topic("coolers"), "all", 0.4, [option("b", 0.2)]).level).toBe("good");
    expect(judge(topic("coolers"), "travel", 1.3, [option("b", 0.9)]).level).toBe("first");
  });
  it("starts with what the purpose is about", () => {
    const list = (["pilot", "power", "quantum"] as const).map((k) => judge(topic(k), "stealth", 1, []));
    expect(inOrder(list, "stealth").map((a) => a.topic.kind)).toEqual(["power", "pilot", "quantum"]);
  });
  it("takes no drive that reaches much less far", () => {
    const now = part("now", { impact: { quantumRangeGm: 100, quantum32Gm: 200 } } as Partial<CandidateView>);
    const short = part("short", { impact: { quantumRangeGm: 50, quantum32Gm: 90 } } as Partial<CandidateView>);
    expect(valueOf(short, "quantum", "travel", now)).toBeNull();
  });
});
