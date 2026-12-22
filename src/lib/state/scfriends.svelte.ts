// Your in-game friends and who of them is online. The list lives Rust-side
// (scfriends.rs), which decides when to ask and announces every change with
// `scfriends:changed` (frontend rule 5); everything here but the refresh is a
// local read. (friends.svelte.ts is the unreleased friends of Starlume's own
// server.)

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { commands, type ScFriendsView } from "$lib/bindings";
import { isCurrent, online } from "$lib/modules/friends/model";
import { settingsStore } from "./settings.svelte";

let _view = $state<ScFriendsView | null>(null);
let _refreshing = $state(false);
let _error = $state("");
let _now = $state(Date.now());

const _online = $derived(online(_view?.friends ?? []));
const _current = $derived(
  isCurrent(_view, _now, settingsStore.current?.friends_visible_minutes ?? 5),
);

export const scFriendsStore = {
  /** Null until the first local read. */
  get view() {
    return _view;
  },
  /** Who was online at the last check, the universe first. */
  get online() {
    return _online;
  },
  /** Whether the last check is recent enough to speak of now. */
  get current() {
    return _current;
  },
  /** How many are online now; null when unknown. */
  get count(): number | null {
    return _current ? _online.length : null;
  },
  get refreshing() {
    return _refreshing;
  },
  /** The last action's error (a check's own lives in the view). */
  get error() {
    return _error;
  },
  /** A clock for ages, one tick a minute. */
  get now() {
    return _now;
  },
};

function take(view: ScFriendsView) {
  _view = view;
  _now = Date.now();
}

export async function loadScFriends(): Promise<void> {
  take(await commands.scFriendsState());
}

// Ref-counted: the sidebar, the Home card and the page share one listener.
let _watchers = 0;
let _unlisten: Promise<UnlistenFn> | null = null;
let _tick: ReturnType<typeof setInterval> | undefined;

/** Keep the store current while a surface shows it. Returns the stop. */
export function watchScFriends(): () => void {
  if (_watchers++ === 0) {
    _unlisten = listen("scfriends:changed", () => void loadScFriends());
    _tick = setInterval(() => (_now = Date.now()), 60_000);
    void loadScFriends();
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    if (--_watchers === 0) {
      void _unlisten?.then((u) => u());
      _unlisten = null;
      clearInterval(_tick);
    }
  };
}

/** Check now (gated Rust-side). */
export async function refreshScFriends(): Promise<void> {
  if (_refreshing) return;
  _refreshing = true;
  const result = await commands.scFriendsRefresh();
  _refreshing = false;
  if (result.status === "ok") {
    _error = "";
    take(result.data);
  } else {
    // A failed check also lands in the view; load it, so it is said once.
    await loadScFriends();
    _error = _view?.error ? "" : result.error.message;
  }
}

/** Switch a friend's notifications for coming online and going offline. */
export async function setFriendNotify(accountId: number, on: boolean): Promise<void> {
  const result = await commands.scFriendsNotify(accountId, on);
  if (result.status === "ok") {
    _error = "";
    take(result.data);
  } else _error = result.error.message;
}
