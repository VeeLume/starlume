// The overlay window's layers (src/routes/overlay, overlay.rs). Rust owns
// what a layer shows and pushes it; the page catches up on mount (frontend
// rules 1 and 6: the store is rebuilt from commands at any time).

import {
  commands,
  type GlassLight,
  type NoAirView,
  type OverlayMiningArc,
  type OverlayMiningLive,
  type OverlayMiningPhase,
  type OverlayMiningReads,
  type OverlayMiningStatus,
  type OverlayMiningView,
  type OverlayNavView,
  type OverlayNeedsView,
  type OverlayPicture,
  type PullUpView,
  type Stops,
} from "$lib/bindings";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

let _mining = $state<OverlayMiningView | null>(null);
let _arc = $state<OverlayMiningArc | null>(null);
let _live = $state<OverlayMiningLive | null>(null);
let _phase = $state<OverlayMiningPhase | null>(null);
let _nav = $state.raw<OverlayNavView | null>(null);
let _needs = $state.raw<OverlayNeedsView | null>(null);
let _air = $state.raw<NoAirView | null>(null);
let _stops = $state.raw<Stops | null>(null);
let _pull = $state.raw<PullUpView | null>(null);
let _ship = $state<string | null>(null);
let _light = $state.raw<Record<string, number>>({});

export const overlayStore = {
  /** The mining layer's scan: the panel as read and how to crack it. */
  get mining() {
    return _mining;
  },
  /** The game's charge arc, as traced. */
  get arc() {
    return _arc;
  },
  /** The arc's reading now: charge, throttle, sway (8 times a second). */
  get live() {
    return _live;
  },
  /** What the layer waits for; `null` while it is gated (no plates). */
  get phase() {
    return _phase;
  },
  /** The way to the target; `null` without one (no plate). */
  get nav() {
    return _nav;
  },
  /** Thirst and hunger; `null` while there is nothing to say. */
  get needs() {
    return _needs;
  },
  /** The sign that there is nothing to breathe; `null` while there is. */
  get air() {
    return _air;
  },
  /** How far the ship flies until it stands; `null` while it is slow. */
  get stops() {
    return _stops;
  },
  /** The ship is about to hit the ground hard; `null` while it is not. */
  get pull() {
    return _pull;
  },
  /** The class of the ship you sit in, whose places hold; `null`: none. */
  get ship() {
    return _ship;
  },
  /** How bright the game is behind each piece (overlay_glass.rs), 0 to 1. */
  get light() {
    return _light;
  },
};

// The rocks the mining layer read over the game, which the Calculator lists,
// and how its reading goes (Rust keeps both: rule 6).
let _status = $state<OverlayMiningStatus | null>(null);

export const overlayTabStore = {
  get status() {
    return _status;
  },
};

// The player's own pictures of the game, on which the Overlay page arranges the
// pieces (overlay_setup.rs keeps the files).
let _pictures = $state.raw<OverlayPicture[]>([]);

export const overlayPictures = {
  get all() {
    return _pictures;
  },
};

export async function loadPictures(): Promise<void> {
  _pictures = await commands.overlayPictures();
}

type Changed = Awaited<ReturnType<typeof commands.overlayPictureTake>>;
/** What went wrong, or "". */
function changed(result: Changed): string {
  if (result.status === "error") return result.error.message;
  _pictures = result.data;
  return "";
}
/** Take a picture of the game now, for a ship or (`null`) every ship. */
export const takePicture = async (ship: string | null) => changed(await commands.overlayPictureTake(ship));
/** Use a screenshot file likewise. */
export const usePicture = async (ship: string | null, path: string) => changed(await commands.overlayPictureUse(ship, path));
export const removePicture = async (ship: string | null) => changed(await commands.overlayPictureRemove(ship));

/** Load the layer's rocks and reading counts (cache-first: rule 2). */
export async function loadOverlayStatus(): Promise<void> {
  _status = await commands.overlayMiningStatus();
}

/** Follow the reading counts; refetch the rocks when they change. */
export async function followOverlayReads(): Promise<UnlistenFn> {
  const stop = await listen<OverlayMiningReads>("overlay:mining-reads", (e) => {
    const rocksChanged = _status?.reads.rocks !== e.payload.rocks;
    if (_status) _status.reads = e.payload;
    if (rocksChanged) void loadOverlayStatus();
  });
  const focus = () => void loadOverlayStatus();
  window.addEventListener("focus", focus);
  void loadOverlayStatus();
  return () => {
    stop();
    window.removeEventListener("focus", focus);
  };
}

/** Catch up and follow the mining layer's pushes. */
export async function followMining(): Promise<UnlistenFn> {
  const stops = await Promise.all([
    listen<OverlayMiningView | null>("overlay:mining", (e) => {
      _mining = e.payload;
    }),
    listen<OverlayMiningArc | null>("overlay:mining-arc", (e) => {
      _arc = e.payload;
    }),
    listen<OverlayMiningLive | null>("overlay:mining-live", (e) => {
      _live = e.payload;
    }),
    listen<OverlayMiningPhase | null>("overlay:mining-phase", (e) => {
      _phase = e.payload;
    }),
  ]);
  const [view, hud] = await Promise.all([commands.overlayMiningState(), commands.overlayMiningHud()]);
  _mining = view;
  _arc = hud.arc;
  _live = hud.live;
  _phase = hud.phase;
  return () => stops.forEach((f) => f());
}

/** Catch up and follow the navigation layer's pushes. */
export async function followNav(): Promise<UnlistenFn> {
  const stop = await listen<OverlayNavView | null>("overlay:nav", (e) => {
    _nav = e.payload;
  });
  _nav = await commands.overlayNavState();
  return stop;
}

/** Catch up and follow the thirst and hunger layer's pushes. */
export async function followNeeds(): Promise<UnlistenFn> {
  const stop = await listen<OverlayNeedsView | null>("overlay:needs", (e) => {
    _needs = e.payload;
  });
  _needs = await commands.overlayNeedsState();
  return stop;
}

/** Catch up and follow the "No air" sign. */
export async function followAir(): Promise<UnlistenFn> {
  const stop = await listen<NoAirView | null>("overlay:air", (e) => {
    _air = e.payload;
  });
  _air = await commands.noAirState();
  return stop;
}

/** Catch up and follow the stopping distances. */
export async function followStops(): Promise<UnlistenFn> {
  const stop = await listen<Stops | null>("overlay:stops", (e) => {
    _stops = e.payload;
  });
  _stops = await commands.overlayStopsState();
  return stop;
}

/** Catch up and follow the "Pull up" sign. */
export async function followPull(): Promise<UnlistenFn> {
  const stop = await listen<PullUpView | null>("overlay:pull", (e) => {
    _pull = e.payload;
  });
  _pull = await commands.pullUpState();
  return stop;
}

/** Catch up and follow the ship you sit in. */
export async function followShip(): Promise<UnlistenFn> {
  const stop = await listen<string | null>("overlay:ship", (e) => {
    _ship = e.payload;
  });
  _ship = await commands.overlayShip();
  return stop;
}

/** Catch up and follow how bright the game is behind the pieces. */
export async function followLight(): Promise<UnlistenFn> {
  const take = (light: GlassLight[]) => (_light = Object.fromEntries(light.map((l) => [l.id, l.light])));
  const stop = await listen<GlassLight[]>("overlay:glass", (e) => take(e.payload));
  take(await commands.overlayGlassState());
  return stop;
}
