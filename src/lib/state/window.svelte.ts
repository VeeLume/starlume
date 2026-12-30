// The app's own window: its title bar is drawn by the page (the kit's
// `Shell.WindowBar`), so the page also says minimize, maximize and close.
// In a plain browser there is no window to move and no bar.

import { isTauri } from "@tauri-apps/api/core";
import { getName } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { WindowControls } from "@veelume/ui";
import { commands } from "$lib/bindings";

/** Whether the page draws the window's title bar. */
export const ownWindow = isTauri();

let maximized = $state(false);
let lit = $state(false);
let name = $state("Starlume");

export const appWindow = {
  /** The app's name, which a dev build has of its own ("Starlume Dev"). */
  get name(): string {
    return name;
  },
};

/** Where the maximize button is, for the native one over it that opens
 *  Windows 11's layout menu (snap.rs). */
function overlay(button: HTMLElement): () => void {
  const place = () => {
    const r = button.getBoundingClientRect();
    const scale = window.devicePixelRatio;
    void commands.placeMaximizeButton({
      x: Math.round(r.left * scale),
      y: Math.round(r.top * scale),
      width: Math.round(r.width * scale),
      height: Math.round(r.height * scale),
    });
  };
  // Its size changes with the text size, its place with the window's.
  const watch = new ResizeObserver(place);
  watch.observe(button);
  window.addEventListener("resize", place);
  return () => {
    watch.disconnect();
    window.removeEventListener("resize", place);
    void commands.placeMaximizeButton(null);
  };
}

export const windowControls: WindowControls = {
  get maximized() {
    return maximized;
  },
  get maximizeLit() {
    return lit;
  },
  minimize: () => void getCurrentWindow().minimize(),
  toggleMaximize: () => void getCurrentWindow().toggleMaximize(),
  // A close request like the system's: `lifecycle.rs` hides to the tray or quits.
  close: () => void getCurrentWindow().close(),
  maximizeButton: overlay,
};

/** Follow the window. Returns the stop. */
export function watchWindow(): () => void {
  const win = getCurrentWindow();
  const read = () => void win.isMaximized().then((m) => (maximized = m));
  read();
  void getName().then((n) => (name = n));
  const ends = [
    win.onResized(read),
    listen<boolean>("maximize-lit", (e) => (lit = e.payload)),
  ];
  return () => ends.forEach((end) => void end.then((stop) => stop()));
}
