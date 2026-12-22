// Friends: order, search and wording of the list. Pure, over the view the
// backend keeps (scfriends.rs).

import type { FriendPlace, ScFriend, ScFriendsView } from "$lib/bindings";
import { clock, postAge } from "$lib/modules/devtracker/time";

const RANK: Record<FriendPlace, number> = { universe: 0, other: 1, menu: 2 };

export const PLACE: Record<FriendPlace, string> = {
  universe: "In the universe",
  menu: "Main menu",
  other: "In game",
};

const byName = (a: ScFriend, b: ScFriend) =>
  a.name.localeCompare(b.name, undefined, { sensitivity: "base" });

/** Who is online: the ones in the universe first, by name. */
export function online(friends: ScFriend[]): ScFriend[] {
  return friends
    .filter((f) => f.place != null)
    .sort((a, b) => RANK[a.place!] - RANK[b.place!] || byName(a, b));
}

/** Who is offline: the ones Starlume saw leave first, latest first, then by
 *  name. */
export function offline(friends: ScFriend[]): ScFriend[] {
  return friends
    .filter((f) => f.place == null)
    .sort((a, b) => (b.last_seen ?? 0) - (a.last_seen ?? 0) || byName(a, b));
}

/** Friends whose name or handle holds the words typed. */
export function matching(friends: ScFriend[], query: string): ScFriend[] {
  const q = query.trim().toLowerCase();
  if (!q) return friends;
  return friends.filter((f) => f.name.toLowerCase().includes(q) || f.handle.toLowerCase().includes(q));
}

const plain = (s: string) => s.toLowerCase().replace(/[\s_-]+/g, "");

/** Whether the handle says more than the name does ("Mara Voss" and
 *  "Mara_Voss" are one). */
export function ownHandle(f: ScFriend): boolean {
  return plain(f.handle) !== plain(f.name);
}

/** "since 20:14", when Starlume saw them come online. */
export function since(f: ScFriend): string {
  return f.since == null ? "" : `since ${clock(f.since)}`;
}

/** "seen 5 min. ago", when Starlume saw them leave. */
export function seen(f: ScFriend, now: number): string {
  return f.last_seen == null ? "" : `seen ${postAge(f.last_seen, now)}`;
}

/** Whether the list still says who is online now: read lately, by the timer
 *  the user set, with room for one late check. After a pause in the tray the
 *  old list says who *was* online, until the next check is back. */
export function isCurrent(view: ScFriendsView | null, now: number, minutes: number): boolean {
  if (!view?.allowed || view.read_at == null) return false;
  return now - view.read_at <= (2 * minutes + 1) * 60_000;
}
