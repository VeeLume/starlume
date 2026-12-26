<script lang="ts">
  // The star map to move around in (UX board "Map"): the system, a planet
  // with its moons, a globe with what stands on it. Dragging turns it, with
  // the right button or Shift it moves; the wheel zooms to the cursor, and
  // far enough out it goes a level up. The picture
  // is a canvas, every place on it a button.
  import { untrack, type Snippet } from "svelte";
  import type { OutpostKind } from "$lib/bindings";
  import { inksOf, type Inks } from "$lib/maps/paint";
  import { gm, km, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { between, hold, scaleOf, shift, under, type View } from "$lib/maps/star/camera";
  import { rocksOf, type GlyphId } from "$lib/maps/star/glyphs";
  import { LAYER, type Mark } from "$lib/maps/star/layers";
  import { focusOf, goal, next, sideWithMost, turnedTo, type At } from "$lib/maps/star/nav";
  import { sceneOf, type Box } from "$lib/maps/star/scene";
  import { paintSky } from "$lib/maps/star/sky";
  import { clamp, type Vec } from "$lib/maps/star/vec";
  import Glyph from "./Glyph.svelte";
  import StageControls from "./StageControls.svelte";
  import StageFoot from "./StageFoot.svelte";

  let {
    atlas,
    at,
    kind,
    marks,
    legs,
    covered,
    onpick,
    onup,
    children,
  }: {
    atlas: Atlas;
    at: At;
    kind: OutpostKind | "";
    marks: Map<string, Mark[]>;
    legs: [Node, Node][];
    /** What the panel takes on the right, px. */
    covered: number;
    onpick: (n: Node) => void;
    onup: () => void;
    children?: Snippet;
  } = $props();

  let el = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let w = $state(0);
  let h = $state(0);
  let view = $state.raw<View | null>(null);
  const size = $derived({ w: Math.max(200, w - covered), h });
  const system = $derived(atlas.systems.get(at.system)!);
  const focus = $derived(focusOf(atlas, at));
  const globe = $derived(!!focus?.globe);

  // ── Moving ────────────────────────────────────────────────────────────────
  let flight = 0;
  function fly(to: View, ms = 700) {
    cancelAnimationFrame(flight);
    const from = view;
    if (!from || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      view = to;
      return;
    }
    const start = performance.now();
    const step = (now: number) => {
      const u = Math.min(1, Math.max(0, now - start) / ms);
      view = between(from, to, u);
      if (u < 1) flight = requestAnimationFrame(step);
    };
    flight = requestAnimationFrame(step);
  }
  // Follows the page: another place flies there, another system or size of
  // the window starts over.
  let was: { atlas: Atlas; at: At; w: number; h: number } | null = null;
  $effect(() => {
    const now = { atlas, at, w, h };
    if (!w || !h) return;
    untrack(() => {
      const from = was;
      was = now;
      if (view && from?.atlas === atlas && from.at === at && from.w === w && from.h === h) return;
      if (!view || !from || from.atlas !== atlas || from.at.system !== at.system || from.w !== w || from.h !== h) {
        cancelAnimationFrame(flight);
        view = goal(atlas, at, from?.at.system === at.system ? view : null, size);
      } else fly(next(atlas, from.at, at, view, size));
    });
  });
  $effect(() => () => cancelAnimationFrame(flight));

  /** All of where one is; keeps how a system is turned. */
  export function whole() {
    if (!view) return;
    const to = goal(atlas, at, view, size);
    fly(globe ? to : { ...to, yaw: view.yaw, pitch: view.pitch });
  }
  /** Turns a globe to the side that has the most of these. */
  export function turnToMost(offs: Vec[]) {
    if (view && offs.length) fly(turnedTo(view, sideWithMost(offs)), 600);
  }
  const flat = $derived(!!view && view.pitch > 80);
  function fromAbove() {
    if (view) fly({ ...view, pitch: flat ? 52 : 90 }, 400);
  }

  const middle = $derived<[number, number]>([size.w / 2, h / 2 + 6]);
  /** Counted from the middle of the view, y up. */
  function local(e: MouseEvent): [number, number] {
    const r = el!.getBoundingClientRect();
    return [e.clientX - r.left - middle[0], middle[1] - (e.clientY - r.top)];
  }
  /** The view held at a spot, not farther from the focus than it reaches. */
  const held = (v: View, spot: [number, number], to: [number, number]) =>
    hold(v, spot, to, focus ? focus.body.pos : [0, 0, 0], focus ? 0.4 : 85);

  function zoom(k: number, to: [number, number] = [0, 0]) {
    if (!view) return;
    cancelAnimationFrame(flight);
    const open = goal(atlas, at, view, size).s;
    const s = view.s * k;
    if (k < 1 && s < open * 0.45 && (focus || at.group)) return onup();
    const zoomed = { ...view, s: clamp(s, open * (focus ? 0.4 : 0.7), focus ? open * 5 : Math.max(open * 6, 4000)) };
    view = globe ? zoomed : held(zoomed, under(view, ...to), to);
  }

  const overPanel = (e: Event) => !!(e.target as HTMLElement).closest("[data-panel]");
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (overPanel(e)) return;
      e.preventDefault();
      zoom(Math.exp(-e.deltaY * 0.0016), local(e));
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  let drag: { x: number; y: number; from: View; moves: boolean; spot: [number, number] } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    if (overPanel(e) || !view) return;
    cancelAnimationFrame(flight);
    drag = { x: e.clientX, y: e.clientY, from: view, moves: e.button === 2 || e.shiftKey, spot: under(view, ...local(e)) };
  }
  function move(e: PointerEvent) {
    if (!drag || !e.buttons || !view) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!moved && Math.hypot(dx, dy) < 5) return;
    if (!moved) el?.setPointerCapture(e.pointerId);
    moved = true;
    const { from, spot, moves } = drag;
    if (moves && focus && globe) view = shift(from, dx, dy, focus.body.pos, focus.body.radius / 1e6);
    else if (moves) view = held(view, spot, local(e));
    else view = { ...view, yaw: from.yaw + dx * 0.3, pitch: clamp(from.pitch + dy * 0.25, focus ? -85 : 6, 90) };
  }
  function up() {
    drag = null;
    // The click that ends a drag comes right after this and picks nothing; a
    // later one, from the keyboard too, does.
    setTimeout(() => (moved = false));
  }
  function pick(n: Node) {
    if (moved) return;
    if (n.kind === "marker") {
      if (view) fly(turnedTo(view, n.off!), 600);
    } else onpick(n);
  }

  // ── The picture ───────────────────────────────────────────────────────────
  const keep = $derived(at.group?.nodes[0]?.kind === "rock" ? new Set(at.group.nodes.map((n) => n.id)) : null);
  const blocked = $derived<Box[]>([
    [w - covered, 0, w, h],
    [0, h - 48, globe ? 250 : 560, h],
    [size.w - 230, h - 52, size.w, h],
  ]);
  const scene = $derived(
    view && w && h && system.nodes.size
      ? sceneOf({ atlas, system, view, w, h, middle, sel: at.sel, kind, keep, marks, legs, blocked })
      : null,
  );
  let inks: Inks | null = null;
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (!scene || !ctx || !canvas || !el) return;
    const dpr = window.devicePixelRatio || 1;
    const [cw, ch] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    paintSky(ctx, scene, at.sel, (inks ??= inksOf(el)), dpr);
  });

  const bar = $derived(view ? scaleOf(view.s) : 1);
  const has = (k: Node["kind"]) => system.places.some((p) => p.kind === k);
  const key = $derived<{ name: string; glyph: GlyphId; hue: string }[]>(
    globe
      ? []
      : [
          { name: "Jump point", glyph: "gateway" as const, hue: "--hue-teal" },
          { name: "Station", glyph: "station" as const, hue: "--text" },
          { name: "City", glyph: "city" as const, hue: "--text-strong" },
          { name: rocksOf(at.system).slice(0, -1), glyph: "rock" as const, hue: "--text-dim" },
        ].filter((k) => has(k.glyph)),
  );
</script>

<div
  class="stage"
  bind:this={el}
  bind:clientWidth={w}
  bind:clientHeight={h}
  use:wheel
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  oncontextmenu={(e) => overPanel(e) || e.preventDefault()}
  role="presentation"
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#each scene?.labels ?? [] as l (l.id)}
    <button
      type="button"
      class="node w{l.weight} {l.side ?? 'r'}"
      class:quiet={!l.side}
      class:hidden={l.half >= 60}
      class:on={l.id === at.sel}
      style="left: {(l.x - l.half).toFixed(1)}px; top: {(l.y - l.half).toFixed(1)}px; width: {(l.half * 2).toFixed(1)}px; height: {(l.half * 2).toFixed(1)}px; --gap: {l.gap.toFixed(1)}px; z-index: {l.layer}"
      aria-label={l.title}
      aria-pressed={l.id === at.sel}
      onclick={() => pick(l.node)}
    >
      <span class="name">{l.name}{#if l.note}<small>{l.note}</small>{/if}</span>
      {#if l.tags.length}
        <span class="tags" style="left: {l.badge[0].toFixed(1)}px; top: {l.badge[1].toFixed(1)}px">
          {#each l.tags as t (t.layer + t.text)}
            <span class="tag {t.layer}" style="--hue: var({LAYER[t.layer].hue}); left: {t.left - 9}px">
              {#if t.icon}<svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER[t.layer].icon} /></svg>{/if}{t.text}
            </span>
          {/each}
        </span>
      {/if}
    </button>
  {/each}

  <StageFoot left={12} right={covered + 216} length={bar >= 0.99 ? gm(bar) : km(bar * 1e6)} width={view ? bar * view.s : 0}>
    {#each key as k (k.name)}<span><Glyph id={k.glyph} hue={k.hue} />{k.name}</span>{/each}
    <span
      ><svg class="mouse" viewBox="0 0 24 24" aria-hidden="true"
        ><path d="M12 2a6 6 0 0 1 6 6v8a6 6 0 0 1-12 0V8a6 6 0 0 1 6-6zM12 2v8M6 10h12" /><path class="button" d="M12.8 3.2A5 5 0 0 1 17 8v1.2h-4.2z" /></svg
      >Move</span
    >
  </StageFoot>
  <StageControls right={covered} whole="Show everything. Drag to turn, right drag or Shift and drag to move" onwhole={whole} onzoom={zoom}>
    <button type="button" aria-pressed={flat} onclick={fromAbove}>From above</button>
  </StageControls>
  {@render children?.()}
</div>

<style>
  .stage {
    position: absolute;
    inset: 0;
    overflow: hidden;
    touch-action: none;
    cursor: grab;
    user-select: none;
  }
  .stage:active {
    cursor: grabbing;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
  }

  /* A place: a button over its symbol, the name on the side that is free. */
  .node {
    all: unset;
    box-sizing: border-box;
    position: absolute;
    border-radius: 999px;
    cursor: pointer;
  }
  .node:hover {
    z-index: 6 !important;
  }
  .node:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .name {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: max-content;
    font-size: 0.78rem;
    line-height: 1.25;
    color: var(--text-dim);
    text-shadow:
      0 0 3px var(--bg-sunk),
      0 0 3px var(--bg-sunk),
      0 1px 2px var(--bg-sunk);
    pointer-events: none;
  }
  .name small {
    font-size: 0.75rem;
    font-weight: normal;
    color: var(--accent);
  }
  .w1 .name {
    font-size: 0.9rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .w2 .name {
    color: var(--text);
  }
  .w4 .name {
    font-family: var(--font-mono);
    font-size: 0.72rem;
  }
  .node:hover .name,
  .on .name {
    color: var(--text-strong);
  }
  .r .name {
    left: calc(100% + var(--gap));
    top: 50%;
    transform: translateY(-50%);
  }
  .l .name {
    right: calc(100% + var(--gap));
    top: 50%;
    transform: translateY(-50%);
    align-items: flex-end;
  }
  .b .name {
    top: calc(100% + var(--gap));
    left: 50%;
    transform: translateX(-50%);
    align-items: center;
  }
  .t .name {
    bottom: calc(100% + var(--gap));
    left: 50%;
    transform: translateX(-50%);
    align-items: center;
  }
  .quiet .name {
    opacity: 0;
  }
  .quiet:hover .name,
  .quiet:focus-visible .name {
    opacity: 1;
    padding: 2px 7px;
    border-radius: var(--radius-chip);
    background: var(--bg-raised);
  }
  /* A globe fills the picture, and the panel names it. */
  .hidden .name {
    display: none;
  }

  .tags {
    position: absolute;
    height: 18px;
    transform: translate(0, -50%);
    pointer-events: none;
  }
  .tag {
    position: absolute;
    top: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    box-sizing: border-box;
    border: 1px solid color-mix(in srgb, var(--hue) 70%, transparent);
    border-radius: 999px;
    background: color-mix(in srgb, var(--hue) 24%, var(--bg-sunk));
    font: 500 11px/1 var(--font-mono);
    color: color-mix(in srgb, var(--hue) 55%, var(--text-strong));
  }
  .tag.trip {
    border-color: var(--bg-sunk);
    background: var(--accent);
    font-weight: 700;
    color: var(--on-accent);
  }
  .tag svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .mouse .button {
    fill: var(--text);
    stroke: none;
  }
</style>
