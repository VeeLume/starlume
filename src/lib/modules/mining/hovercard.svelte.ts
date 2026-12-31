// What a part does, shown beside it while one rests on it: the hover card of
// your lasers and modules, the gadgets and the crew. The kit's `data-tip` carries plain words only, and its
// `Explain` belongs to a single value, not to a row one can press.
//
// One list has one card: `createPartTip()`, `{@attach tip.for(part)}` on each
// row, and one `<PartTip {tip} />`.

import type { Attachment } from "svelte/attachments";
import type { FxKey } from "./format";

export interface TipPart {
  title: string;
  /** A second name beside it, such as the ship. */
  detail?: string;
  /** Its own figures. */
  facts?: { label: string; value: string }[];
  /** What it does to the rock, in percent. */
  fx?: Record<FxKey, number>;
  /** The lasers it brings, each with its modules in their colours. */
  lasers?: { name: string; modules: { name: string; hue: string }[] }[];
  /** A last line. */
  note?: string;
}

/** Marks the box a part stands in: the card opens beside that, not over it. */
export const TIP_BESIDE = "data-tip-beside";

/** As long as the kit's own tooltips wait, and as short a time between two. */
const REST_MS = 500;
const FOLLOWS_MS = 300;
export const TIP_ID = "part-tip";

export type PartTipState = ReturnType<typeof createPartTip>;

export function createPartTip() {
  let shown = $state.raw<{ on: HTMLElement; part: TipPart } | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let left = 0;

  function hide() {
    clearTimeout(timer);
    if (!shown) return;
    shown.on.removeAttribute("aria-describedby");
    shown = null;
    left = performance.now();
  }
  function rest(on: HTMLElement, part: TipPart) {
    hide();
    timer = setTimeout(
      () => {
        if (!on.isConnected) return;
        shown = { on, part };
        on.setAttribute("aria-describedby", TIP_ID);
      },
      performance.now() - left < FOLLOWS_MS ? 0 : REST_MS,
    );
  }

  return {
    get shown() {
      return shown;
    },
    hide,
    /** Null where there is nothing to say. */
    for:
      (part: TipPart | null): Attachment<HTMLElement> =>
      (on) => {
        if (!part) return;
        const enter = (e: PointerEvent) => e.pointerType !== "touch" && rest(on, part);
        const focus = () => on.matches(":focus-visible") && rest(on, part);
        on.addEventListener("pointerenter", enter);
        on.addEventListener("pointerleave", hide);
        on.addEventListener("pointerdown", hide);
        on.addEventListener("focus", focus);
        on.addEventListener("blur", hide);
        return () => {
          if (shown?.on === on) hide();
          on.removeEventListener("pointerenter", enter);
          on.removeEventListener("pointerleave", hide);
          on.removeEventListener("pointerdown", hide);
          on.removeEventListener("focus", focus);
          on.removeEventListener("blur", hide);
        };
      },
  };
}
