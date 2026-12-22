import { describe, expect, it } from "vitest";
import type { Digest, SessionSummary } from "$lib/bindings";
import {
  balanceLine,
  byDay,
  channels,
  compact,
  dayStart,
  defaultChannel,
  isShort,
  ofChannel,
  perHour,
  plainTitle,
  standouts,
  stretchOf,
  totalsOf,
  trend,
} from "./stretch";

// Contracts, titles and classes below are made up.

const MIN = 60_000;
const HOUR = 60 * MIN;
/** Noon, local time, so a day's edges are far. */
const NOW = new Date(2026, 5, 30, 12).getTime();
/** `days` before NOW, at `hour`. */
const at = (days: number, hour = 12) => new Date(2026, 5, 30 - days, hour).getTime();

const NO_DIGEST: Digest = {
  rev: 1,
  money: [],
  contracts: [],
  ships: [],
  missions_failed: 0,
  missions_abandoned: 0,
  deaths: 0,
};

function session(
  start: number,
  hours: number,
  over: Partial<Omit<SessionSummary, "digest">> & { digest?: Partial<Digest> } = {},
): SessionSummary {
  return {
    id: String(start),
    started_at: start,
    ended_at: start + hours * HOUR,
    channel: "LIVE",
    branch: null,
    build: null,
    sources: { log: true, telemetry: true },
    shards: [],
    entries: 1,
    missions_completed: 0,
    ships_destroyed: 0,
    ships_lost: 0,
    opening_balance: 1000,
    latest_balance: 1000,
    net: 0,
    ...over,
    digest: { ...NO_DIGEST, ...over.digest },
  };
}

const run = (contract: string, title: string | null, completed: number, paid: number, minutes: number) => ({
  contract,
  title,
  completed,
  paid,
  timed: completed,
  timed_ms: minutes * MIN,
  timed_paid: paid,
});

describe("stretchOf", () => {
  it("takes whole days, today included", () => {
    const history = [session(at(0, 1), 1), session(at(6, 1), 1), session(at(7, 23), 1)];
    const week = stretchOf(history, "7", NOW);
    expect(week.sessions.map((s) => s.id)).toEqual([history[0].id, history[1].id]);
    expect(week.buckets).toHaveLength(7);
    expect(week.buckets.map((b) => b.sessions)).toEqual([1, 0, 0, 0, 0, 0, 1]);
    expect(week.from).toBe(dayStart(at(6)));
  });

  it("compares with the time before only when that was recorded whole", () => {
    const now = [session(at(1), 1)];
    expect(stretchOf([...now, session(at(9), 2)], "7", NOW).before).toBeNull();
    const before = stretchOf([...now, session(at(9), 2), session(at(20), 5)], "7", NOW).before;
    expect(before?.played).toBe(2 * HOUR);
  });

  it("counts cargo as its profit, not as income and spending", () => {
    const s = session(at(1), 2, {
      digest: {
        money: [
          { cause: "trade", gained: 900, spent: 700 },
          { cause: "missions", gained: 500, spent: 0 },
          { cause: "shops", gained: 0, spent: 60 },
        ],
      },
    });
    const { totals, flows } = stretchOf([s], "7", NOW);
    expect([totals.earned, totals.spent, totals.net]).toEqual([700, 60, 640]);
    expect(flows).toEqual([
      { cause: "missions", net: 500 },
      { cause: "trade", net: 200 },
      { cause: "shops", net: -60 },
    ]);
  });

  it("adds a contract's runs over the sessions", () => {
    const history = [
      session(at(1), 1, { digest: { contracts: [run("Hunt_E", "Hunt - (Vex Oru)", 1, 100, 10)] } }),
      session(at(2), 1, { digest: { contracts: [run("Hunt_E", null, 3, 300, 10)] } }),
    ];
    expect(stretchOf(history, "7", NOW).contracts).toEqual([
      { key: "Hunt_E", title: "Hunt", contract: "Hunt_E", completed: 4, paid: 400, minutes: 5, hourly: 1200 },
    ]);
  });

  it("shows a long history by week", () => {
    const all = stretchOf([session(at(1), 1), session(at(200), 1)], "all", NOW);
    expect(all.unit).toBe("week");
    expect(all.buckets.reduce((n, b) => n + b.sessions, 0)).toBe(2);
    expect(all.before).toBeNull();
  });

  it("stands with no history at all", () => {
    const empty = stretchOf([], "all", NOW);
    expect(empty.totals.sessions).toBe(0);
    expect(standouts(empty, NOW)).toEqual({ best: null, longest: null, contract: null, ship: null });
  });
});

describe("rates", () => {
  it("divide by the time a balance was read, and need some of it", () => {
    const money = [{ cause: "missions" as const, gained: 600, spent: 0 }];
    const read = session(at(1), 2, { digest: { money } });
    const blind = session(at(2), 5, { opening_balance: null });
    expect(perHour(totalsOf([read, blind], NOW))).toBe(300);
    expect(perHour(totalsOf([blind], NOW))).toBeNull();
  });
});

describe("standouts", () => {
  it("names a contract only after a few runs of it", () => {
    const one = run("Once", "Once", 1, 9000, 1);
    const often = run("Often", "Often", 3, 300, 30);
    const s = session(at(1), 1, { digest: { contracts: [one, often] } });
    expect(standouts(stretchOf([s], "7", NOW), NOW).contract?.key).toBe("Often");
  });

  it("has no best session when none made anything", () => {
    const s = session(at(1), 1, { net: -50 });
    expect(standouts(stretchOf([s], "7", NOW), NOW).best).toBeNull();
  });
});

describe("the session list", () => {
  it("keeps the channels apart, LIVE first", () => {
    const history = [session(at(1), 1, { channel: "PTU" }), session(at(2), 1), session(at(3), 1, { channel: null })];
    expect(channels(history)).toEqual(["PTU", "LIVE"]);
    expect(defaultChannel(history)).toBe("LIVE");
    expect(ofChannel(history, "LIVE")).toHaveLength(2);
  });

  it("folds the starts that came to nothing", () => {
    const start = session(at(1, 10), 0.1);
    const paid = session(at(1, 11), 0.1, { missions_completed: 1 });
    expect([isShort(start, NOW), isShort(paid, NOW)]).toEqual([true, false]);
    const [day] = byDay([paid, start], NOW);
    expect([day.sessions.length, day.short.length]).toEqual([1, 1]);
  });
});

describe("drawing", () => {
  it("skips the days without a value in the trend", () => {
    expect(trend([null, 2, null, 4], 3)).toEqual([null, 2, 2, 3]);
  });

  it("runs the balance from the left edge to the last reading", () => {
    const l = balanceLine([{ at: 25, value: 10 }, { at: 75, value: 30 }], 0, 100, 100, 50);
    expect(l?.line).toBe("M0 50 L25 50 L75 0");
    expect(l?.end).toEqual({ x: 75, y: 0 });
    expect(balanceLine([], 0, 100, 100, 50)).toBeNull();
  });

  it("shortens an amount the same way in every language", () => {
    expect([940, 353_143.8, 999_600, 17_000_000].map(compact)).toEqual(["940", "353K", "1M", "17M"]);
  });

  it("drops a contract title's target and tags", () => {
    expect(plainTitle("Clear Out - (Doran Pike)")).toBe("Clear Out");
    expect(plainTitle("Simple Job [Illegal]")).toBe("Simple Job");
    expect(plainTitle("[Solo]")).toBe("[Solo]");
  });
});
