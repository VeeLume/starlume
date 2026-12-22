<script lang="ts" module>
  /** What a graph knows at one place along it. */
  export interface Reading {
    /** A number is an amount; anything else comes worded. */
    value: number | string;
    /** What the value counts; aUEC unless said. */
    unit?: string;
    /** When, as the tip says it. */
    when: string;
    /** Where the dot sits, as shares of the drawing's width and height;
     *  without it (bars) nothing is marked. */
    dot: { x: number; y: number } | null;
  }
</script>

<script lang="ts">
  // The value under the pointer, for every graph of the Session Log: a small
  // box that follows the mouse, and on a line a dot. Lies over the drawing
  // and takes no pointer itself, so what is under it stays clickable.
  import { amount } from "./model";

  let {
    host,
    read,
  }: {
    /** The element whose hover counts; may be larger than the drawing. */
    host: HTMLElement | null | undefined;
    /** The value at a share of the drawing's width (0 to 1). */
    read: (pos: number) => Reading | null;
  } = $props();

  /** From the pointer to the box. */
  const OFF = 14;

  let plot = $state<HTMLElement | null>(null);
  let box = $state<HTMLElement | null>(null);
  let over = $state<{ pos: number; x: number; y: number } | null>(null);
  let width = $state(0);
  let height = $state(0);
  const reading = $derived(over && read(over.pos));

  $effect(() => {
    if (!host) return;
    const el = host;
    const move = (e: PointerEvent) => {
      const area = plot?.getBoundingClientRect();
      if (!area?.width) return;
      const pos = Math.min(1, Math.max(0, (e.clientX - area.left) / area.width));
      over = { pos, x: e.clientX, y: e.clientY };
    };
    const leave = () => (over = null);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerleave", leave);
    return () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerleave", leave);
    };
  });

  // In the top layer: the cards and panes around the graphs clip.
  $effect(() => {
    if (reading) box?.showPopover();
    else box?.hidePopover();
  });

  // Right of and above the pointer; on the other side where that would leave
  // the window.
  const left = $derived(
    over ? (over.x + OFF + width > window.innerWidth - 8 ? over.x - OFF - width : over.x + OFF) : 0,
  );
  const top = $derived(over ? (over.y - OFF - height < 8 ? over.y + OFF : over.y - OFF - height) : 0);
</script>

<div class="plot" bind:this={plot} aria-hidden="true">
  {#if reading?.dot}
    <span class="at" style:left="{reading.dot.x * 100}%"></span>
    <i style:left="{reading.dot.x * 100}%" style:top="{reading.dot.y * 100}%"></i>
  {/if}
</div>
<div
  class="tip"
  popover="manual"
  aria-hidden="true"
  bind:this={box}
  bind:offsetWidth={width}
  bind:offsetHeight={height}
  style:left="{left}px"
  style:top="{top}px"
>
  {#if reading}
    <b>{typeof reading.value === "number" ? amount(reading.value) : reading.value}</b>
    <span>{reading.unit ?? "aUEC"}</span>
    <p>{reading.when}</p>
  {/if}
</div>

<style>
  .plot {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .at {
    position: absolute;
    top: 0;
    bottom: 0;
    border-left: 1px solid color-mix(in srgb, var(--text) 22%, transparent);
  }
  i {
    position: absolute;
    width: 9px;
    height: 9px;
    margin: -4.5px 0 0 -4.5px;
    border: 2px solid var(--bg-raised);
    border-radius: 50%;
    background: var(--text-strong);
  }
  .tip {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 7px 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md, 8px);
    background: var(--bg-raised);
    box-shadow: var(--shadow-toast);
    font-size: var(--text-small);
    color: var(--text-dim);
    white-space: nowrap;
    pointer-events: none;
  }
  b {
    font-family: var(--font-mono);
    font-size: 0.95rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  p {
    margin: 2px 0 0;
  }
</style>
