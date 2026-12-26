// The pictures of the containers loot comes in, drawn from the player's own
// install the way the inventory draws an item, and kept for the app's life
// (frontend rule "stores own data"). There are a few dozen, small ones.
//
// One canvas draws them one after the other. It goes away soon after the
// last one, with its GPU memory and the textures read for it: nobody opens
// an item all the time, and Starlume sits in the tray.

import { Cell, Library, type RenderSource, type SceneItem } from "@veelume/sc-render";
import { tauriSource } from "@veelume/sc-render/tauri";
import { listen } from "@tauri-apps/api/event";
import { commands } from "$lib/bindings";

/** Pixels high: the opened row's tile on a dense screen. */
const HEIGHT = 256;
/** How long the canvas waits for the next picture. */
const LINGER_MS = 5000;
const LIGHTS = { lightScale: 2, ambient: 0.15, env: 2 };

/** Object URLs by channel and container; "" for one that cannot be drawn. */
let _pictures = $state.raw<Record<string, string>>({});
const _asked = new Set<string>();
let _last: Promise<void> = Promise.resolve();
let _cell: Cell | null = null;
let _source: RenderSource | null = null;
let _timer: ReturnType<typeof setTimeout> | undefined;
let _listening = false;
/** Raised by a new build: what is still being drawn is of the old one. */
let _build = 0;

const keyOf = (channel: string, picture: number) => `${channel}|${picture}`;

/** The picture's URL; "" when there is none, undefined until it is drawn. */
export const boxPicture = (channel: string, picture: number): string | undefined => _pictures[keyOf(channel, picture)];

/** Draw a picture unless it is there or on its way. */
export function askBoxPicture(channel: string, picture: number): void {
  if (!_listening) {
    _listening = true;
    void listen("data:changed", forget);
  }
  const key = keyOf(channel, picture);
  if (_asked.has(key)) return;
  _asked.add(key);
  const build = _build;
  _last = _last.then(async () => {
    if (build !== _build) return;
    let url = "";
    try {
      url = await draw(channel, picture);
    } catch (e) {
      console.warn("a box picture failed:", e);
    }
    if (build === _build) _pictures = { ..._pictures, [key]: url };
    else if (url) URL.revokeObjectURL(url);
  });
}

async function draw(channel: string, picture: number): Promise<string> {
  const result = await commands.catalogBox(channel, picture);
  if (result.status === "error") throw new Error(result.error.message);
  const { scene, install } = result.data;
  clearTimeout(_timer);
  try {
    const source = tauriSource(install ?? undefined);
    if (source !== _source) rest();
    _source = source;
    _cell ??= new Cell(document.createElement("canvas"), source);
    // Square: what is drawn is cut out below.
    await _cell.show({ ...(scene as SceneItem), aspect: 1 }, LIGHTS);
    const canvas = trimmed(_cell.capture(HEIGHT * 1.5));
    const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/webp", 0.9));
    if (!blob) throw new Error("the canvas gave no image");
    return URL.createObjectURL(blob);
  } finally {
    _timer = setTimeout(rest, LINGER_MS);
  }
}

/** The canvas without the empty margin around what is drawn. */
function trimmed(from: HTMLCanvasElement): HTMLCanvasElement {
  const { width, height } = from;
  const { data } = from.getContext("2d")!.getImageData(0, 0, width, height);
  let [left, top, right, bottom] = [width, height, -1, -1];
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3] < 8) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
    }
  if (right < 0) throw new Error("nothing was drawn");
  const out = document.createElement("canvas");
  out.width = right - left + 1;
  out.height = bottom - top + 1;
  out.getContext("2d")!.drawImage(from, -left, -top);
  return out;
}

/** Let the canvas go. */
function rest(): void {
  clearTimeout(_timer);
  _cell?.dispose();
  _cell = null;
  if (_source) Library.of(_source).evict();
  _source = null;
}

/** Another build: its containers may look different, and are numbered anew. */
function forget(): void {
  _build++;
  _asked.clear();
  for (const url of Object.values(_pictures)) if (url) URL.revokeObjectURL(url);
  _pictures = {};
}
