<script lang="ts">
  // The mining layer at the game's HUD (decision 01a20dd2, board
  // OverlayArc4): marks beside the CHARGE LEVEL arc where the throttle
  // changes next, and the instruction stacked on the LASER readout. Nothing
  // else: the game draws its window, overcharge and bar.
  //
  // Placed in the game's own pixels (overlay_mining.rs sends the arc in the
  // overlay window's physical px), so CSS px are those over the device
  // pixel ratio; sizes are the board's, in px of the reference HUD (arc
  // 557 px tall at 2560x1440) times the HUD's scale.
  import type { GuideView, OverlayMiningArc, OverlayMiningLive } from "$lib/bindings";
  import { steps as stepsOf } from "./format";
  import { instruction, marks as marksOf } from "./overlayHud";

  let {
    arc,
    live,
    guide,
  }: { arc: OverlayMiningArc; live: OverlayMiningLive | null; guide: GuideView } = $props();

  // Measured on the board against the traced arc (2026-11-24 laranite frame).
  const MARK_DX = 34;
  const CENTRE_DX = 8;
  const UP_TOP = -60;
  const HOLD_TOP = -64;
  const DOWN_TOP = -7;
  /** The down instruction's height: value, gap, triangle. */
  const DOWN_H = 54;

  const dpr = typeof window === "undefined" ? 1 : window.devicePixelRatio || 1;
  const u = $derived(arc.scale / dpr);
  const shift = $derived(live?.shift ?? [0, 0]);
  const steps = $derived(stepsOf(guide));
  // The readout and the instruction above or below it, top to bottom: a
  // mark there goes to the arc's inner side instead.
  const busy = $derived([
    (arc.readout[1] + shift[1]) / dpr + (HOLD_TOP - 4) * u,
    (arc.readout[3] + shift[1]) / dpr + (DOWN_TOP + DOWN_H) * u,
  ]);
  const marks = $derived(
    marksOf(steps, guide).map((m) => {
      const p = arc.points[Math.min(100, Math.max(0, Math.round(m.at * 100)))];
      const y = (p[1] + shift[1]) / dpr;
      const inner = y > busy[0] && y < busy[1];
      const x = (p[0] + shift[0]) / dpr + (inner ? -MARK_DX : MARK_DX) * u;
      return { ...m, x, y, inner };
    }),
  );
  const todo = $derived(live ? instruction(steps, guide, live.charge, live.throttle) : null);
  const at = $derived.by(() => {
    const [l, t, r, b] = arc.readout;
    const x = ((l + r) / 2 + shift[0]) / dpr + CENTRE_DX * u;
    const top = (v: number) => (v + shift[1]) / dpr;
    if (!todo) return null;
    if (todo.dir === "up") return { x, y: top(t) + UP_TOP * u };
    if (todo.dir === "hold") return { x, y: top(t) + HOLD_TOP * u };
    return { x, y: top(b) + DOWN_TOP * u };
  });
</script>

{#snippet tx(t: string)}
  <span class="tx"><span class="gl">{t}</span><span class="tu">{t}</span><span class="fi">{t}</span></span>
{/snippet}

<div class="hud" style:--u={u}>
  {#each marks as m (m.at)}
    <div class="mark h-{m.hue}" class:inner={m.inner} style:left="{m.x}px" style:top="{m.y}px">
      {#if m.inner}
        {@render tx(m.label)}
        <svg viewBox="0 0 10 13" preserveAspectRatio="none" aria-hidden="true"><path d="M0 0 10 6.5 0 13z" /></svg>
      {:else}
        <svg viewBox="0 0 10 13" preserveAspectRatio="none" aria-hidden="true"><path d="M10 0 0 6.5 10 13z" /></svg>
        {@render tx(m.label)}
      {/if}
    </div>
  {/each}
  {#if todo && at}
    <div class="do h-{todo.hue}" style:left="{at.x}px" style:top="{at.y}px">
      {#if todo.dir === "up"}
        <svg viewBox="0 0 20 14" aria-hidden="true"><path d="M10 0 20 14H0z" /></svg>
      {/if}
      <b>{@render tx(todo.value)}</b>
      {#if todo.word}<span class="word">{@render tx(todo.word)}</span>{/if}
      {#if todo.dir === "down"}
        <svg viewBox="0 0 20 14" aria-hidden="true"><path d="M10 14 0 0h20z" /></svg>
      {/if}
    </div>
  {/if}
</div>

<style>
  /* --u: CSS px per reference px. The board's sizes (at its HUD scale
     0.946) over that scale. */
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
    font-family: var(--font-display);
    font-weight: 700;
    line-height: 1;
  }
  .h-up {
    --h: color-mix(in srgb, var(--text) 88%, var(--warn) 12%);
  }
  .h-good {
    --h: var(--good);
  }
  .h-warn {
    --h: color-mix(in srgb, var(--bad) 60%, var(--hue-apricot));
  }
  .mark,
  .do {
    position: absolute;
    white-space: nowrap;
    /* the HUD sways a few px a tick: follow it smoothly */
    transition:
      left 0.12s linear,
      top 0.12s linear;
  }
  .mark {
    display: flex;
    align-items: baseline;
    gap: calc(var(--u) * 6.3px);
    transform: translateY(-50%);
    font-size: calc(var(--u) * 22px);
  }
  /* left of the arc: its right edge at the point */
  .mark.inner {
    transform: translate(-100%, -50%);
  }
  .mark svg {
    width: 0.5em;
    height: 0.66em;
    flex: none;
  }
  .do {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: calc(var(--u) * 5.3px);
    transform: translateX(-50%);
  }
  .do b {
    font-size: calc(var(--u) * 32px);
    font-weight: 700;
  }
  .do .word {
    font-size: calc(var(--u) * 18px);
  }
  .do svg {
    width: calc(var(--u) * 21px);
    height: calc(var(--u) * 15px);
  }
  svg {
    fill: currentColor;
    color: var(--h);
    filter: drop-shadow(0 0 calc(var(--u) * 4.2px) var(--h)) blur(calc(var(--u) * 0.53px));
  }
  /* A filament in a glass tube: a wide glow of the hue, the bold letter as
     the tube, the bold letter again as the hot filament. */
  .tx {
    position: relative;
    display: inline-block;
  }
  .tx .gl,
  .tx .fi {
    position: absolute;
    left: 0;
    top: 0;
  }
  .tx .gl {
    color: var(--h);
    filter: blur(calc(var(--u) * 6.3px));
  }
  .tx .tu {
    color: var(--h);
    filter: blur(calc(var(--u) * 3.7px));
  }
  .tx .fi {
    color: color-mix(in srgb, var(--h) 75%, var(--text-strong));
    filter: blur(calc(var(--u) * 0.53px));
  }
</style>
