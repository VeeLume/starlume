<script lang="ts">
  // One floor plan to move around in (UX board "Map", floor maps): drag
  // moves it, the wheel zooms to the cursor. The plan is a canvas, the marks
  // on it are buttons. The panels the page lays over it are its children;
  // `inset` is what they cover, so the plan sits in what is left.
  import { untrack, type Snippet } from "svelte";
  import type { PlaceMap } from "$lib/bindings";
  import { LOOK } from "$lib/maps/look";
  import type { Spot } from "$lib/maps/model";
  import { inksOf, paint, planOf, type Inks, type Plan } from "$lib/maps/paint";
  import { bounds, fit, pan, place, scaleBar, zoom, type Box, type Mark, type Stage, type View } from "$lib/maps/view";

  let {
    map,
    floor,
    spots,
    sel,
    type,
    inset,
    blocked = [],
    onpick,
    children,
  }: {
    map: PlaceMap;
    floor: number;
    spots: Spot[];
    /** The picked spot, by id. */
    sel: string;
    /** Only this kind; empty: all. */
    type: string;
    /** Left, top, right, bottom: what the panels cover, px. */
    inset: Box;
    /** Panels names keep clear of, from the stage's size. */
    blocked?: ((w: number, h: number) => Box)[];
    onpick: (id: string) => void;
    children?: Snippet;
  } = $props();

  let el = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let w = $state(0);
  let h = $state(0);
  let view = $state.raw<View>({ x: 0, y: 0, s: 1 });

  const stage = $derived<Stage>({ w, h, free: [inset[0], inset[1], Math.max(inset[0] + 80, w - inset[2]), Math.max(inset[1] + 80, h - inset[3])] });
  const box = $derived(bounds(map.floors[floor]));
  const whole = $derived(fit(box, stage));

  // ── The plan ──────────────────────────────────────────────────────────────
  // Paths of a floor are made when it is first shown; a map's go with it.
  let plans: { of: PlaceMap; at: Map<number, Plan> } | null = null;
  function plan(i: number): Plan {
    if (plans?.of !== map) plans = { of: map, at: new Map() };
    let p = plans.at.get(i);
    if (!p) plans.at.set(i, (p = planOf(map.floors[i])));
    return p;
  }
  let inks: Inks | null = null;
  let frame = 0;
  $effect(() => {
    void [map, floor, view, stage];
    if (!canvas || !w || !h) return;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(draw);
  });
  function draw() {
    const ctx = canvas?.getContext("2d");
    if (!ctx || !canvas || !el) return;
    const dpr = window.devicePixelRatio || 1;
    const [cw, ch] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    inks ??= inksOf(el);
    const others = map.floors.flatMap((_, i) => (i === floor ? [] : [plan(i)]));
    paint(ctx, plan(floor), others, view, stage, dpr, inks);
  }

  // ── Moving ────────────────────────────────────────────────────────────────
  let flight = 0;
  function fly(to: View) {
    cancelAnimationFrame(flight);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      view = to;
      return;
    }
    const from = view;
    const start = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, Math.max(0, now - start) / 320);
      const e = 1 - (1 - t) ** 3;
      view = { x: from.x + (to.x - from.x) * e, y: from.y + (to.y - from.y) * e, s: from.s * (to.s / from.s) ** e };
      if (t < 1) flight = requestAnimationFrame(step);
    };
    flight = requestAnimationFrame(step);
  }
  // Another floor or place, or another size, starts with the whole floor.
  $effect(() => {
    void [map, floor, w, h];
    untrack(() => {
      cancelAnimationFrame(flight);
      const p = picked;
      view = p ? near(p) : whole;
    });
  });
  const picked = $derived(spots.find((s) => s.id === sel && s.floor === floor));
  /** Close enough to see the rooms around a spot. */
  const near = (p: Spot): View => ({ x: p.at[0], y: p.at[1], s: Math.min(14, Math.max(whole.s, 7)) });
  $effect(() => {
    const p = picked;
    if (p) untrack(() => shown(p) || fly(near(p)));
  });
  /** On screen already, clear of the panels: then the plan stays put. */
  function shown(p: Spot): boolean {
    const [l, t, r, b] = stage.free;
    const x = (l + r) / 2 + (p.at[0] - view.x) * view.s;
    const y = (t + b) / 2 - (p.at[1] - view.y) * view.s;
    return x > l + 30 && x < r - 30 && y > t + 30 && y < b - 30;
  }
  const local = (e: MouseEvent): [number, number] => {
    const r = el!.getBoundingClientRect();
    return [e.clientX - r.left - (stage.free[0] + stage.free[2]) / 2, e.clientY - r.top - (stage.free[1] + stage.free[3]) / 2];
  };
  const overPanel = (e: Event) => !!(e.target as HTMLElement).closest("[data-panel]");
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (overPanel(e)) return;
      e.preventDefault();
      cancelAnimationFrame(flight);
      view = zoom(view, Math.exp(-e.deltaY * 0.0016), whole, local(e));
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  let drag: { x: number; y: number; from: View } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    if (overPanel(e)) return;
    cancelAnimationFrame(flight);
    drag = { x: e.clientX, y: e.clientY, from: view };
  }
  function move(e: PointerEvent) {
    if (!drag || !e.buttons) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!moved && Math.hypot(dx, dy) < 5) return;
    if (!moved) el?.setPointerCapture(e.pointerId);
    moved = true;
    view = pan(drag.from, dx, dy, box);
  }
  function up() {
    drag = null;
  }
  const closer = (k: number) => fly(zoom(view, k, whole));

  // ── The marks ─────────────────────────────────────────────────────────────
  const here = $derived(spots.filter((s) => s.floor === floor && (!type || s.kind === type || s.id === sel)));
  const byId = $derived(new Map(here.map((s) => [s.id, s])));
  const marks = $derived<Mark[]>([
    // A door shows as a line in its colour already.
    ...here.map((s) => {
      const small = (s.quiet || s.kind.startsWith("door_")) && s.id !== sel && type !== s.kind;
      return { id: s.id, at: s.at, name: s.name, rank: small ? 5 : 3, kind: small ? ("small" as const) : ("spot" as const) };
    }),
    ...map.floors[floor].rooms.map((r, i) => ({
      id: `room${i}`,
      at: [r.at[0] / 100, r.at[1] / 100] as [number, number],
      name: r.name,
      rank: 4,
      kind: "room" as const,
    })),
  ]);
  const placed = $derived(
    w && h
      ? place(
          marks,
          view,
          stage,
          blocked.map((b) => b(w, h)),
          sel || undefined,
        )
      : [],
  );
  const names = $derived(new Map(marks.map((m) => [m.id, m])));
  const bar = $derived(scaleBar(view.s));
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
  role="presentation"
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#each placed as p (p.id)}
    {@const mark = names.get(p.id)}
    {@const spot = byId.get(p.id)}
    {#if spot && mark}
      <button
        type="button"
        class="mark {p.side ?? 'r'}"
        class:small={mark.kind === "small"}
        class:quiet={!p.side}
        class:on={spot.id === sel}
        style="--hue: var({LOOK[spot.kind].hue}); left: {p.x}px; top: {p.y}px"
        aria-label={spot.name}
        aria-pressed={spot.id === sel}
        onclick={() => !moved && onpick(spot.id)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={LOOK[spot.kind].icon} /></svg>
        <span class="name">{spot.name}</span>
      </button>
    {:else if mark}
      <span class="room" style="left: {p.x}px; top: {p.y}px">{mark.name}</span>
    {/if}
  {/each}

  <div class="foot" style="left: {inset[0] + 12}px">
    <span class="bar"><span>{bar} m</span><i style="width: {Math.round(bar * view.s)}px"></i></span>
    <span class="key"><svg viewBox="0 0 24 16" aria-hidden="true"><path class="door" d="M3 8h18" /></svg>Door</span>
    <span class="key"><svg viewBox="0 0 24 16" aria-hidden="true"><path d="M3 3h18v10H3zM7.5 3v10M12 3v10M16.5 3v10" /></svg>Stairs</span>
  </div>
  <div class="ctl" data-panel style="right: {inset[2] + 12}px">
    <button type="button" title="Show the whole floor" aria-label="Show the whole floor" onclick={() => fly(whole)}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 3H5a2 2 0 0 0-2 2v3M21 8V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3M16 21h3a2 2 0 0 0 2-2v-3" /></svg>
    </button>
    <button type="button" aria-label="Zoom out" onclick={() => closer(1 / 1.5)}>−</button>
    <button type="button" aria-label="Zoom in" onclick={() => closer(1.5)}>+</button>
  </div>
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
    width: 100%;
    height: 100%;
    display: block;
  }

  /* A spot: a button over the plan, its name on the side that is free. */
  .mark {
    all: unset;
    box-sizing: border-box;
    position: absolute;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin: -12px 0 0 -12px;
    border: 1px solid color-mix(in srgb, var(--hue) 65%, var(--bg-sunk));
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--hue) 20%, var(--bg-sunk));
    color: color-mix(in srgb, var(--hue) 45%, var(--text-strong));
    cursor: pointer;
  }
  .mark:hover {
    z-index: 3;
  }
  .mark:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .mark svg {
    width: 14px;
    height: 14px;
  }
  .mark.small {
    width: 18px;
    height: 18px;
    margin: -9px 0 0 -9px;
    border-color: transparent;
    background: color-mix(in srgb, var(--bg-sunk) 80%, transparent);
    color: color-mix(in srgb, var(--hue) 55%, var(--text-dim));
  }
  .mark.small svg {
    width: 12px;
    height: 12px;
  }
  .mark.on {
    z-index: 2;
    border-color: var(--bg-sunk);
    background: var(--accent);
    color: var(--on-accent);
  }
  .name,
  .room {
    position: absolute;
    width: max-content;
    font-size: 0.8rem;
    line-height: 18px;
    color: var(--text);
    text-shadow:
      0 0 3px var(--bg-sunk),
      0 0 3px var(--bg-sunk),
      0 1px 2px var(--bg-sunk);
    pointer-events: none;
  }
  .room {
    transform: translate(-50%, -50%);
    font-size: 0.76rem;
    color: var(--text-dim);
  }
  .mark:hover .name,
  .mark.on .name {
    color: var(--text-strong);
  }
  .r .name {
    left: calc(100% + 5px);
  }
  .l .name {
    right: calc(100% + 5px);
  }
  .b .name {
    top: calc(100% + 1px);
    left: 50%;
    transform: translateX(-50%);
  }
  .t .name {
    bottom: calc(100% + 1px);
    left: 50%;
    transform: translateX(-50%);
  }
  .quiet .name {
    opacity: 0;
  }
  .quiet:hover .name,
  .quiet:focus-visible .name,
  .quiet.on .name {
    opacity: 1;
    padding: 0 7px;
    border-radius: var(--radius-chip);
    background: var(--bg-raised);
  }

  .foot {
    position: absolute;
    bottom: 12px;
    display: flex;
    align-items: flex-end;
    gap: 14px;
    padding: 5px 9px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg-sunk) 72%, transparent);
    font-size: 0.75rem;
    color: var(--text-dim);
    pointer-events: none;
  }
  /* As wide as the longest bar: the key beside it never moves. */
  .bar {
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 124px;
    font-family: var(--font-mono);
    font-size: 0.72rem;
  }
  .bar i {
    display: block;
    height: 5px;
    box-sizing: border-box;
    border: 1px solid var(--text-faint);
    border-top: 0;
  }
  .key {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .key svg {
    width: 20px;
    height: 14px;
    stroke-width: 1.3;
  }
  .key .door {
    stroke-width: 3;
  }

  .ctl {
    position: absolute;
    bottom: 12px;
    display: flex;
    gap: 6px;
    cursor: auto;
  }
  .ctl button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    place-items: center;
    min-width: 32px;
    height: 32px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-raised);
    color: var(--text-dim);
    font-size: 0.9rem;
    cursor: pointer;
  }
  .ctl button:hover {
    border-color: color-mix(in srgb, var(--text) 25%, var(--border));
    color: var(--text);
  }
  .ctl button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .ctl svg {
    width: 15px;
    height: 15px;
  }
</style>
