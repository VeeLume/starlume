// The overlay window's layers (src/routes/overlay, overlay.rs). Rust owns
// what a layer shows and pushes it; the page catches up on mount (frontend
// rules 1 and 6: the store is rebuilt from commands at any time).

import { commands, type OverlayMiningView } from "$lib/bindings";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

let _mining = $state<OverlayMiningView | null>(null);

export const overlayStore = {
  /** The mining layer's card: the scan as read and how to crack it. */
  get mining() {
    return _mining;
  },
};

/** Catch up and follow the mining layer's pushes. */
export async function followMining(): Promise<UnlistenFn> {
  const unlisten = await listen<OverlayMiningView | null>("overlay:mining", (e) => {
    _mining = e.payload;
  });
  _mining = await commands.overlayMiningState();
  return unlisten;
}
