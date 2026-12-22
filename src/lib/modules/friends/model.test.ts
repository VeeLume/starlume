import { describe, expect, it } from "vitest";
import type { FriendPlace, ScFriend, ScFriendsView } from "$lib/bindings";
import { isCurrent, matching, offline, online, ownHandle } from "./model";

const f = (name: string, place: FriendPlace | null, last_seen: number | null = null): ScFriend => ({
  account_id: name.length,
  handle: `h_${name}`,
  name,
  place,
  since: null,
  last_seen,
  notify: false,
});

const names = (l: ScFriend[]) => l.map((x) => x.name);

describe("friends", () => {
  const list = [f("zoe", "menu"), f("Mara", "universe"), f("abel", "universe"), f("Kit", null), f("ann", null), f("Rex", null, 5)];

  it("puts who is in the universe before who is in the menu", () => {
    expect(names(online(list))).toEqual(["abel", "Mara", "zoe"]);
  });

  it("puts who just left first among the offline", () => {
    expect(names(offline(list))).toEqual(["Rex", "ann", "Kit"]);
  });

  it("finds by name or handle", () => {
    expect(names(matching(list, " MAR "))).toEqual(["Mara"]);
    expect(names(matching(list, "H_KIT"))).toEqual(["Kit"]);
    expect(names(matching(list, "nobody"))).toEqual([]);
  });

  it("shows a handle only when it differs", () => {
    expect(ownHandle({ ...f("Mara Voss", null), handle: "Mara_Voss" })).toBe(false);
    expect(ownHandle({ ...f("Mara Voss", null), handle: "Rook22" })).toBe(true);
  });

  it("stops calling an old list current", () => {
    const view = (read_at: number | null, allowed = true): ScFriendsView => ({ allowed, friends: [], read_at, error: null });
    expect(isCurrent(view(0), 11 * 60_000, 5)).toBe(true);
    expect(isCurrent(view(0), 12 * 60_000, 5)).toBe(false);
    expect(isCurrent(view(null), 0, 5)).toBe(false);
    expect(isCurrent(view(0, false), 0, 5)).toBe(false);
    expect(isCurrent(null, 0, 5)).toBe(false);
  });
});
