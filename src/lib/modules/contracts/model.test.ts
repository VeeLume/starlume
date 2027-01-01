import { describe, expect, it } from "vitest";
import type { MissionEntryView, RepRequirementView } from "$lib/bindings";
import {
  blueprintChance,
  briefing,
  briefingStart,
  cargoOf,
  countsPoints,
  factionsOf,
  foldMissions,
  gatesLeft,
  groupMissions,
  ladderOf,
  meetingsOf,
  minutesOf,
  nameOf,
  oddsText,
  ownRep,
  ownRequirement,
  payOf,
  plainText,
  poolDraw,
  rangeOf,
  rangeText,
  rankFill,
  rankIndex,
  rankName,
  reasonOf,
  rowFor,
  runsAll,
  runsOf,
  sortMissions,
  span,
  standingOf,
  textParts,
  waveName,
  whereText,
  windowText,
  type MissionRow,
  type You,
} from "./model";

// The Headhunters ladder on LIVE 4.10.3 (FactionReputationScope).
const HH = [
  ["Neutral", 0],
  ["Jr. Contractor", 800],
  ["Contractor", 2200],
  ["Sr. Contractor", 5800],
  ["Veteran Contractor", 15000],
  ["Head Contractor", 38000],
  ["Elite Contractor", 95250],
].map(([name, min_reputation], i) => ({ id: `hh${i}`, name: name as string, min_reputation: min_reputation as number }));

const req = (faction: string, min: string | null, max: string | null, minIdx: number | null = null): RepRequirementView => ({
  faction,
  min_rank: min,
  max_rank: max,
  min_rank_index: minIdx,
  max_rank_index: null,
  exclude: false,
  scope: "d31bd373-35ab-4ea4-b0a7-0ccc867ef082",
  ladder: HH,
  faction_geid: faction === "Headhunters" ? "100" : "200",
});

// Simple Hit in Bloom, as cooked (trimmed to what the row reads).
/** A mission behind one chain gate of `need` points on tag "t". */
function chained(missions: MissionEntryView["chain_required"], need = 1): MissionEntryView {
  return simpleHit({ chain_required: missions, chain_gates: [{ need, tags: ["t"], missions }] });
}

function simpleHit(over: Partial<MissionEntryView> = {}): MissionEntryView {
  return {
    mission_id: "m1",
    title: "Simple Hit",
    debug_name: "HH_Pyro_RegionB_LRT_Criminals_KillShip",
    description: null,
    category: { name: "Bounty Hunter", icon: "" },
    faction: { guid: "hh", name: "Headhunters", geid: "100" },
    difficulty: null,
    payout: { calculated: true, fixed: null, estimate: 58000, buy_in: 0, time_to_complete: 14 },
    once_only: false,
    shareable: false,
    illegal: true,
    cooldown_seconds: null,
    abandon_cooldown_seconds: null,
    scrip: [],
    reputation: [{ faction_guid: "hh", amount: 75 }],
    item_rewards: [],
    blueprint_rewards: [
      {
        pool_name: "BP_REWARDS_HeadHuntersMercenaryShipRegionB",
        chance: 1,
        blueprints: ["HeatSink", "Dominance-3", "Dominance-2", "HeatSafe", "Dominance-1"].map((n, i) => ({
          blueprint_record_guid: `bp${i}`,
          name: n,
          weight: 1,
        })),
      },
    ],
    event_rewards: [],
    rep_required: [req("Headhunters", "Jr. Contractor", "Elite Contractor", 1)],
    chain_required: [],
    chain_gates: [],
    locations: [{ system: "Pyro", name: "Bloom", places: Array.from({ length: 21 }, (_, i) => ({ name: `P${i}`, record_name: `p${i}`, kind: null })) }],
    encounters: [],
    cargo: [],
    placeholders: [],
    instance_count: 1,
    contracts: ["HH_Pyro_RegionB_LRT_Criminals_KillShip"],
    facts: {} as MissionEntryView["facts"],
    ...over,
  } as MissionEntryView;
}

describe("the rank window", () => {
  it("reads the window off the ladder by name", () => {
    const l = ladderOf(req("Headhunters", "Jr. Contractor", "Elite Contractor"))!;
    expect([l.lo, l.hi]).toEqual([1, 6]);
    expect(windowText(l)).toBe("From Jr. Contractor");
  });
  it("names a one-rank window and an open one", () => {
    expect(windowText(ladderOf(req("Headhunters", "Neutral", "Neutral"))!)).toBe("Neutral only");
    expect(windowText(ladderOf(req("Headhunters", "Neutral", null))!)).toBe("Any rank");
    expect(windowText(ladderOf(req("Headhunters", "Contractor", "Veteran Contractor"))!)).toBe("Contractor to Veteran Contractor");
    expect(windowText(ladderOf(req("Headhunters", "Neutral", "Contractor"))!)).toBe("Up to Contractor");
    expect(rangeText(req("Headhunters", "Contractor", null))).toBe("Contractor or higher");
  });
  it("does not print the placeholders of ranks without names", () => {
    const ladder = ["Hated", "<= PLACEHOLDER =>", "Neutral", "<= PLACEHOLDER =>"].map((name, i) => ({ id: name + i, name, min_reputation: i * 10 - 20 }));
    const at = (min: string | null, index: number | null = null) => ladderOf({ ...req("Ruto", min, null, index), ladder })!;
    expect(windowText(at("<= PLACEHOLDER =>"))).toBe("Rank not named");
    expect(windowText(at("Elite Contractor"))).toBe("From Elite Contractor");
    expect(windowText(at(null, 3))).toBe("From 10 rep");
    expect([0, 1, 3].map((i) => rankName(at(null), i))).toEqual(["Hated", "Hated", "Neutral"]);
    expect(rankName(at(null), -1)).toBeNull();
  });
  it("has no ladder without a scope", () => {
    expect(ladderOf({ ...req("X", "Neutral", null), ladder: [] })).toBeNull();
  });
  it("takes the strictest of two requirements on the own faction", () => {
    const m = simpleHit({ rep_required: [req("Headhunters", "Neutral", null, 0), req("Headhunters", "Contractor", null, 2)] });
    expect(ownRequirement(m)?.min_rank).toBe("Contractor");
  });
});

describe("texts the game fills in", () => {
  it("shows a slot as the word for what goes there", () => {
    expect(textParts("Hunt [TargetName] in [Location|Address]")).toEqual([
      { text: "Hunt ", slot: false },
      { text: "target", slot: true },
      { text: " in ", slot: false },
      { text: "place", slot: true },
    ]);
    expect(plainText("[RaceTrack] at [Pyro|x]")).toBe("race track at Pyro");
    expect(nameOf("[title]")).toBe("a mission without a name");
  });
  it("cleans a briefing of drawn rules, and keeps the game's marks", () => {
    expect(briefing("Hello.\\n-------------\\n\\n\\n<EM4>[Location]</EM4>")).toBe("Hello.\n\n<EM4>place</EM4>");
    expect(briefing(null)).toBe("");
  });
  it("begins a cut briefing where it says what it is about", () => {
    const about = "InterSec requires a skilled contractor to eliminate a group of criminals in Nyx.";
    expect(briefingStart(`MISSION SPECS\n\nArea of Operation: Nyx System\nBriefing: ${about}\n\nPay is good.`)).toBe(`${about} Pay is good.`);
    expect(briefingStart("Hi,\n\nBring it over.")).toBe("Hi, Bring it over.");
  });
  it("names a wave in words", () => {
    expect(waveName("ShipWave01Wrapper")).toBe("Ship wave 1");
    expect(waveName("")).toBe("Ships");
  });
});

describe("what a run gives and takes", () => {
  it("pay, rep and time", () => {
    expect(payOf(simpleHit())).toBe(58000);
    expect(ownRep(simpleHit())).toBe(75);
    expect(minutesOf(simpleHit())).toEqual({ min: 14, yours: false });
    expect([span(14), span(150)]).toEqual(["14 min", "2.5 h"]);
  });
  it("time: your measured runs before the game's estimate", () => {
    const yours = { HH_Pyro_RegionB_LRT_Criminals_KillShip: 3.2, Other: 40 };
    expect(minutesOf(simpleHit(), yours)).toEqual({ min: 3.2, yours: true });
    expect(minutesOf(simpleHit(), { Other: 40 })?.yours).toBe(false);
  });
});

describe("odds for one blueprint", () => {
  it("a run gives one of the pool's blueprints you lack", () => {
    expect(blueprintChance(simpleHit(), "bp0")).toBeCloseTo(0.2);
    expect(oddsText(blueprintChance(simpleHit(), "bp0"))).toBe("1 in 5");
    expect(runsAll(poolDraw(simpleHit(), "bp0"))).toBe(5);
    // Two of the five owned: three left, the wanted one among them.
    const owned = new Set(["bp1", "bp2"]);
    const d = poolDraw(simpleHit(), "bp0", (g) => owned.has(g));
    expect(d).toEqual({ chance: 1, left: 3 });
    expect(runsAll(d)).toBe(3);
    expect(blueprintChance(simpleHit(), "bp0", (g) => owned.has(g))).toBeCloseTo(1 / 3);
  });
  it("a blueprint not in the pools has no odds", () => {
    expect(blueprintChance(simpleHit(), "nope")).toBe(0);
    expect(poolDraw(simpleHit(), "nope")).toBeNull();
    expect(runsAll(null)).toBeNull();
  });
});

describe("your standing", () => {
  const row = (score: number, standing: string | null, geid = "100") => ({
    org_geid: geid,
    scope: "FactionReputation",
    scope_id: "d31bd373-35ab-4ea4-b0a7-0ccc867ef082",
    score,
    standing_id: standing,
    standing_min: null,
  });
  const none = new Set<string>();

  it("finds your rank by score, also when a patch moved the ranks since", () => {
    const l = ladderOf(req("Headhunters", "Jr. Contractor", null, 1))!;
    expect(rankIndex(l, row(1000, "hh1"))).toBe(1);
    expect(rankIndex(l, row(2500, null))).toBe(2);
    // Read as Jr. Contractor when Contractor began later than it does now.
    expect(rankIndex(l, row(2388, "hh1"))).toBe(2);
    expect(rankIndex(l, row(-5, "hh0"))).toBe(0);
    expect(rowFor(req("Headhunters", "Neutral", null), [row(1, null, "999")])).toBeNull();
  });
  it("sorts a mission by what stands between you and it", () => {
    expect(standingOf(simpleHit(), [row(1000, "hh1")], none)).toBe("open");
    expect(standingOf(simpleHit(), [row(100, "hh0")], none)).toBe("higher");
    expect(standingOf(simpleHit({ rep_required: [req("Headhunters", "Neutral", "Neutral", 0)] }), [row(1000, "hh1")], none)).toBe(
      "outgrown",
    );
    // The reading lists only who you have rep with: no row is 0 rep.
    expect(standingOf(simpleHit(), [], none)).toBe("higher");
    expect(standingOf(simpleHit({ rep_required: [req("Headhunters", "Neutral", null, 0)] }), [], none)).toBe("open");
  });
  it("an exclusion you sit in closes it; one you do not, does not", () => {
    const cfp = { ...req("Citizens For Prosperity", "Neutral", "Elite Contractor"), exclude: true };
    const m = simpleHit({ rep_required: [cfp, req("Headhunters", "Jr. Contractor", null, 1)] });
    expect(standingOf(m, [row(1000, "hh1"), row(0, "hh0", "200")], none)).toBe("closed");
    expect(standingOf(m, [row(1000, "hh1"), row(-500, null, "200")], none)).toBe("open");
    // No rep with the rival closes nothing.
    expect(standingOf(m, [row(1000, "hh1")], none)).toBe("open");
  });
  it("chain steps and once-only contracts follow your completed contracts", () => {
    const chain = [{ mission_id: "a", title: "Setting a Trap", once_only: false, contracts: ["Trap_1", "Trap_2"], adds: 1 }];
    const m = chained(chain);
    expect(standingOf(m, [row(1000, "hh1")], none)).toBe("after");
    expect(gatesLeft(m, new Set(["Trap_2"]))).toEqual([]);
    // Any one mission of a gate opens it.
    const either = chained([...chain, { mission_id: "b", title: "X", once_only: false, contracts: ["X_1"], adds: 1 }]);
    expect(gatesLeft(either, new Set(["X_1"]))).toEqual([]);
    expect(gatesLeft(either, none)).toHaveLength(1);
    expect(standingOf(m, [row(1000, "hh1")], new Set(["Trap_2"]))).toBe("open");
    // Every gate must open: a second one keeps it a step.
    const two = { ...m, chain_gates: [...m.chain_gates, { need: 1, tags: ["u"], missions: [{ mission_id: "c", title: "Intro", once_only: true, contracts: ["Intro_1"], adds: 1 }] }] };
    expect(standingOf(two, [row(1000, "hh1")], new Set(["Trap_2"]))).toBe("after");
    expect(standingOf(two, [row(1000, "hh1")], new Set(["Trap_2", "Intro_1"]))).toBe("open");
    expect(standingOf(simpleHit({ once_only: true }), [row(1000, "hh1")], new Set(["HH_Pyro_RegionB_LRT_Criminals_KillShip"]))).toBe("done");
  });
  it("a rank with somebody else is that faction's to ask, not the mission's own", () => {
    const m = simpleHit({ rep_required: [req("Citizens For Prosperity", "Contractor", null, 2)] });
    expect(ownRequirement(m)).toBeNull();
    expect(standingOf(m, [row(1000, null)], none)).toBe("faction");
    expect(standingOf(m, [row(2300, null, "200")], none)).toBe("open");
  });
});

describe("one mission, its versions", () => {
  const you = (score: number, completed: string[] = [], tags: [string, number][] = []): You => ({
    rows: [{ org_geid: "100", scope: "FactionReputation", scope_id: "d31bd373-35ab-4ea4-b0a7-0ccc867ef082", score, standing_id: null, standing_min: null }],
    completed: new Set(completed),
    tags: new Map(tags),
  });
  const pay = (estimate: number, minutes = 14) => ({ calculated: true, fixed: null, estimate, buy_in: 0, time_to_complete: minutes });
  const place = (system: string, name: string) => [{ system, name, places: [{ name: "P", record_name: "p", kind: null }] }];
  const reason = (r: MissionRow, y: You) => reasonOf(r, r.versions[0], y);

  it("folds places and pays into one row, best pay first", () => {
    const [r, ...rest] = foldMissions(
      [simpleHit({ payout: pay(36000) }), simpleHit({ mission_id: "m2", locations: place("Pyro", "Terminus") }), simpleHit({ mission_id: "m3", title: "Other" })],
      null,
    );
    expect(rest).toHaveLength(1);
    expect(r.versions.map((v) => v.id)).toEqual(["m2", "m1"]);
    expect([r.key, r.pay, r.rep, r.standing]).toEqual(["m2", 58000, 75, null]);
    expect(whereText(r.versions)).toBe("2 regions in Pyro");
    expect(whereText([r.versions[0]])).toBe("Terminus, Pyro");
  });
  it("counts entries that are the same in all it shows once, and finds them by any id", () => {
    const [r] = foldMissions([simpleHit({ contracts: ["A"] }), simpleHit({ mission_id: "m2", contracts: ["B"] })], null);
    expect(r.versions).toHaveLength(1);
    expect(r.versions[0].ids).toEqual(["m1", "m2"]);
    expect(r.versions[0].m.contracts).toEqual(["A", "B"]);
  });
  it("keeps apart what is open to you and what is not", () => {
    const rows = foldMissions([simpleHit(), simpleHit({ mission_id: "m2", rep_required: [req("Headhunters", "Sr. Contractor", null, 3)] })], you(2388));
    expect(rows.map((r) => r.standing)).toEqual(["open", "higher"]);
    expect(rows[1].lo).toBe(3);
  });
  it("says what stands in the way", () => {
    const one = (over: Partial<MissionEntryView>, y: You) => {
      const [r] = foldMissions([simpleHit(over)], y);
      return reason(r, y);
    };
    expect(one({}, you(2388))).toBe("");
    expect(one({}, you(100))).toBe("From Jr. Contractor");
    expect(one({ rep_required: [req("Headhunters", "Neutral", "Neutral", 0)] }, you(1000))).toBe("Up to Neutral");
    expect(one({}, { ...you(0), rows: [] })).toBe("From Jr. Contractor");
    expect(one({ once_only: true }, you(1000, ["HH_Pyro_RegionB_LRT_Criminals_KillShip"]))).toBe("Done, once only");
    expect(one({ rep_required: [req("Citizens For Prosperity", "Jr. Contractor", null, 1)] }, you(1000))).toBe("Needs Citizens For Prosperity Jr. Contractor");
    const theirs = { ...you(1000).rows[0], org_geid: "200" };
    const cfp = { ...req("Citizens For Prosperity", "Neutral", null), exclude: true };
    expect(one({ rep_required: [cfp] }, { ...you(1000), rows: [...you(1000).rows, theirs] })).toBe("Closed by your Citizens For Prosperity standing");
  });
  it("names the mission to run first, and the runs that are left", () => {
    const ways = [
      { mission_id: "a", title: "Resource Raiders", once_only: false, contracts: ["Raid_1"], adds: 150 },
      { mission_id: "b", title: "Urgent Rescue", once_only: false, contracts: ["Rescue_1"], adds: 675 },
    ];
    const after = (m: MissionEntryView, y: You) => reason(foldMissions([m], y)[0], y);
    expect(after(chained(ways.slice(0, 1)), you(1000))).toBe("After Resource Raiders");
    expect(after(chained(ways, 5000), you(1000))).toBe("After 8 runs of Urgent Rescue or 1 other");
    expect(after(chained(ways, 5000), you(1000, [], [["t", 4500]]))).toBe("After 1 more run of Urgent Rescue or 1 other");
    expect(runsOf(5000, ways[0])).toBe(34);
    expect(countsPoints(chained(ways, 5000).chain_gates[0])).toBe(true);
  });

  const neutral = [req("Headhunters", "Neutral", null, 0)];
  const list = [
    simpleHit(),
    simpleHit({ mission_id: "m2", title: "Drop", category: { name: "Hauling - Stellar", icon: "" }, rep_required: neutral, payout: pay(90000, 60) }),
    simpleHit({ mission_id: "m3", title: "Haul", category: { name: "Hauling - Planetary", icon: "" }, rep_required: neutral, payout: pay(1000, 1) }),
    simpleHit({ mission_id: "m4", title: "Later", rep_required: [req("Headhunters", "Veteran Contractor", null, 4)] }),
    simpleHit({ mission_id: "m5", title: "Party", event_rewards: [{ event: "e", ladders: [] }] }),
    simpleHit({ mission_id: "m6", title: "<= PLACEHOLDER =>", payout: pay(999999) }),
    simpleHit({ mission_id: "m7", title: "Alone", faction: null, rep_required: [] }),
  ];
  it("sums a faction up: your rank, what you can take, what each rank opens", () => {
    const [hh, ...rest] = factionsOf(foldMissions(list, you(2388)), you(2388));
    expect(rest).toEqual([]);
    expect([hh.name, hh.you, hh.score, hh.missions, hh.open]).toEqual(["Headhunters", 2, 2388, 5, 4]);
    expect(hh.perRank).toEqual([2, 2, 0, 0, 1, 0, 0]);
    const [unread] = factionsOf(foldMissions(list, null), null);
    expect([unread.you, unread.score, unread.open]).toEqual([-1, null, 0]);
    const nobody = { ...you(0), rows: [] };
    const [fresh] = factionsOf(foldMissions(list, nobody), nobody);
    expect([fresh.you, fresh.score, fresh.open]).toEqual([0, 0, 2]);
  });
  it("groups a faction by kind of work, then by the rank ahead", () => {
    const rows = sortMissions(foldMissions(list, you(2388)), "pays");
    const [hh] = factionsOf(rows, you(2388));
    const of = (gs: ReturnType<typeof groupMissions>) => gs.map((g) => [g.label, g.rows.map((r) => r.title).join()]);
    const own = rows.filter((r) => r.faction === "Headhunters");
    expect(of(groupMissions(own, hh))).toEqual([
      ["Bounty Hunter", "Simple Hit,HH_Pyro_RegionB_LRT_Criminals_KillShip"],
      ["Hauling", "Drop,Haul"],
      ["From Veteran Contractor", "Later"],
      ["Only while an event runs", "Party"],
    ]);
    expect(of(groupMissions(own, hh, 4)).map(([label]) => label)).toEqual(["From Veteran Contractor", "Also open at Veteran Contractor"]);
    expect(groupMissions(rows, null).map((g) => g.label)).toEqual(["You can take", "Higher rank", "Only while an event runs"]);
    expect(groupMissions(foldMissions(list, null), null)[0].label).toBe("Missions");
  });
  it("sorts by what a minute pays, untitled records last", () => {
    const titles = (sort: string) => sortMissions(foldMissions(list.slice(1, 6), null), sort).map((r) => r.title);
    expect(titles("paymin").slice(0, 2)).toEqual(["Later", "Party"]);
    expect(titles("time")[0]).toBe("Haul");
    expect(titles("name")).toEqual(["Drop", "Haul", "Later", "Party", "HH_Pyro_RegionB_LRT_Criminals_KillShip"]);
  });
  it("says how full each rank's bar is", () => {
    const [hh] = factionsOf(foldMissions(list, you(4000)), you(4000));
    expect([hh.work, hh.ladder!.ranks.map((_, i) => rankFill(hh, i))]).toEqual(["Bounty Hunter", [100, 100, 50, 0, 0, 0, 0]]);
    const [unread] = factionsOf(foldMissions(list, null), null);
    expect(rankFill(unread, 0)).toBe(0);
  });
  it("sums up who you meet", () => {
    const wave = (name: string, max: number, ships = ["Drake Cutlass Black", "Esperia Blade", "Vanduul Blade"], faction = "NineTails") => ({
      ...{ name, cargo: [], spawns: [] },
      ships: [{ count_min: 1, count_max: max, ships, factions: [faction] }],
    });
    const soldier = { count_min: 2, count_max: 4, concurrent: 2, kinds: ["PU_Soldier"], factions: ["NineTails"], allied: false, target: false };
    const waves = [
      wave("ShipToDefend", 1, ["Aegis Idris-P"], "UEE_Navy"),
      wave("Ship_To_Defend_2", 1, ["Aegis Idris-P"], "UEE_Navy"),
      wave("Wave_01", 3),
      wave("EscortReinforcementsWave01", 2, []),
      { ...wave("Guards", 1), ships: [], spawns: [soldier, soldier, { ...soldier, kinds: ["Medic"], allied: true, factions: ["UEE_Navy"] }] },
    ];
    expect(meetingsOf(simpleHit({ encounters: [{ label: "", difficulty: null, kind: "ships", waves }] }))).toEqual({
      waves: [
        { min: 1, max: 3, groups: [{ name: "Cutlass Black, Blade", min: 1, max: 3 }] },
        { min: 1, max: 2, groups: [{ name: "Any ship", min: 1, max: 2 }] },
      ],
      ships: { min: 2, max: 5 },
      friends: [
        { name: "Idris-P", min: 2, max: 2, what: "to guard" },
        { name: "Medic", min: 2, max: 4, what: "with you" },
      ],
      people: [{ name: "Soldier", min: 4, max: 8 }],
      onFoot: { min: 4, max: 8 },
      from: ["Nine Tails"],
    });
  });
  it("counts goods the game lists twice once", () => {
    const leg = (commodity: string, min_scu: number, max_scu = 0) => ({ commodity, commodity_guid: null, min_scu, max_scu, max_box: 8 });
    const c = cargoOf(simpleHit({ cargo: [leg("Hydrogen", 32), leg("Stims", 6, 40), leg("Hydrogen", 32)] }));
    expect(c).toEqual({ goods: [{ name: "Stims", min: 6, max: 40 }, { name: "Hydrogen", min: 32, max: 32 }], min: 38, max: 72 });
    expect([rangeOf(c), rangeOf(c.goods[1])]).toEqual(["38 to 72", "32"]);
  });
});
