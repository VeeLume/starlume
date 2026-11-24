// The overlay window's layers (src/routes/overlay, overlay.rs). Rust owns
// what a layer shows and pushes it; the page catches up on mount (frontend
// rules 1 and 6: the store is rebuilt from commands at any time).

import {
  commands,
  type OverlayMiningArc,
  type OverlayMiningLive,
  type OverlayMiningView,
} from "$lib/bindings";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

let _mining = $state<OverlayMiningView | null>(null);
let _arc = $state<OverlayMiningArc | null>(null);
let _live = $state<OverlayMiningLive | null>(null);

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
};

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
  ]);
  const [view, hud] = await Promise.all([commands.overlayMiningState(), commands.overlayMiningHud()]);
  _mining = view;
  _arc = hud.arc;
  _live = hud.live;
  return () => stops.forEach((f) => f());
}
