// The overlay window's layers (src/routes/overlay, overlay.rs). Rust owns
// what a layer shows and pushes it; the page catches up on mount (frontend
// rules 1 and 6: the store is rebuilt from commands at any time).

import {
  commands,
  type NoAirView,
  type OverlayMiningArc,
  type OverlayMiningLive,
  type OverlayMiningPhase,
  type OverlayMiningReads,
  type OverlayMiningStatus,
  type OverlayMiningView,
  type OverlayNavView,
  type OverlayNeedsView,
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
};

// The mining layer as the main window's Overlay tab shows it: the rocks it
// read and how its reading goes (Rust keeps both: rule 6).
let _status = $state<OverlayMiningStatus | null>(null);

export const overlayTabStore = {
  get status() {
    return _status;
  },
};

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
