<script lang="ts">
  // The star map to move around in (UX board "Map"): the system, a planet
  // with its moons, a globe with what stands on it. Dragging turns it, with
  // the right button or Shift it moves; the wheel zooms on the middle at a
  // planet, in a system on what is under the cursor. The page follows the zoom: close enough to a planet one is there, far enough
  // out one is back in the system. The picture is a canvas, every place on it a button.
  import { untrack, type Snippet } from "svelte";
  import type { OutpostKind, Service } from "$lib/bindings";
  import { inksOf, type Inks } from "$lib/maps/paint";
  import { gm, isBody, km, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { LEAST, around, between, hold, homed, onto, scaleOf, settled, shift, under, type View } from "$lib/maps/star/camera";
  import { rocksOf, type GlyphId } from "$lib/maps/star/glyphs";
  import type { Mark } from "$lib/maps/star/layers";
  import type { Tip } from "$lib/maps/star/panel";
  import { LEAVE, ahead, below, focusOf, goal, intoFrom, intoOf, next, pairOf, sideWithMost, turnedTo, type At } from "$lib/maps/star/nav";
  import { sceneOf, type Box, type Corner, type Label, type Side } from "$lib/maps/star/scene";
  import { ReliefPainter, type Relief } from "$lib/maps/star/relief";
  import { paintSky } from "$lib/maps/star/sky";
  import { clamp, type Vec } from "$lib/maps/star/vec";
  import Glyph from "./Glyph.svelte";
  import LayerTag from "./LayerTag.svelte";
  import StageControls from "./StageControls.svelte";
  import StageFoot from "./StageFoot.svelte";
  import StarTip from "./StarTip.svelte";

  let {
    atlas,
    at,
    kind,
    marks,
    legs,
    covered,
    corner,
    tip,
    lit,
    relief,
    onglobe,
    onpick,
    onenter,
    oninto,
    ondown,
    onup,
    resting = false,
    children,
  }: {
    atlas: Atlas;
    at: At;
    kind: OutpostKind | "";
    marks: Map<string, Mark[]>;
    legs: [Node, Node][];
    /** What the panel takes on the right, px. */
    covered: number;
    /** What the legend takes at the top left, px. */
    corner: [number, number];
    /** What to say about a place in short. */
    tip: (n: Node, title: string, of: Node[]) => Tip;
    /** The services the map shows. */
    lit: Service[];
    /** A body's ground, once it is read. */
    relief: (id: string) => Relief | null | undefined;
    /** This body's ground is in the picture. */
    onglobe: (id: string) => void;
    onpick: (n: Node) => void;
    /** Zoomed in as far as this planet. */
    onenter: (n: Node) => void;
    /** Zoomed in on this place as far as the map goes. */
    oninto: (n: Node) => void;
    /** Zoomed in on a moon, or on the planet's ground. */
    ondown: (to: At) => void;
    onup: () => void;
    /** Something lies over it. */
    resting?: boolean;
    children?: Snippet;
  } = $props();

  let el = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let w = $state(0);
  let h = $state(0);
  let view = $state.raw<View | null>(null);
  /** What is free between the legend and the panel. */
  const size = $derived({ w: Math.max(200, w - covered - corner[0]), h });
  const system = $derived(atlas.systems.get(at.system)!);
  const focus = $derived(focusOf(atlas, at));
  const globe = $derived(!!focus?.globe);
  const pair = $derived(pairOf(atlas, at));

  // ── Moving ────────────────────────────────────────────────────────────────
  let flight = 0;
  function fly(to: View, ms = 700) {
    cancelAnimationFrame(flight);
    still();
    sides.clear();
    corners.clear();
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
  /** Got there by zooming: the page follows, and the view only as far as the
   *  planet has to come to the middle. */
  let zoomedTo: { sel: string; stays?: boolean } | null = null;
  /** Until when the flight to an opened planet is not to be zoomed out of its way. */
  let landing = 0;
  /** Back from inside a place: the wheel rests until it is let go of. */
  let arrived = false;
  $effect(() => {
    const now = { atlas, at, w, h };
    if (!w || !h) return;
    untrack(() => {
      const from = was;
      was = now;
      const there = zoomedTo?.sel === at.sel && !at.group;
      const zoomedIn = !zoomedTo?.stays;
      if (from?.at !== at) zoomedTo = null;
      if (view && there && from?.atlas === atlas && from.at.system === at.system && from.w === w && from.h === h) {
        if (at.sel && zoomedIn) fly({ ...goal(atlas, at, view, size), yaw: view.yaw, pitch: view.pitch }, 430);
        return;
      }
      if (view && from?.atlas === atlas && from.at === at && from.w === w && from.h === h) return;
      if (!view || !from || from.atlas !== atlas || from.at.system !== at.system || from.w !== w || from.h !== h) {
        cancelAnimationFrame(flight);
        still();
        sides.clear();
        corners.clear();
        view = goal(atlas, at, from?.at.system === at.system ? view : null, size);
      } else fly(next(atlas, from.at, at, view, size));
    });
  });
  $effect(() => () => {
    cancelAnimationFrame(flight);
    still();
  });
  // The wheel that led here does not zoom on.
  $effect(() => {
    if (!resting) [landing, arrived] = [performance.now() + 450, true];
    untrack(still);
  });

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

  const middle = $derived<[number, number]>([corner[0] + size.w / 2, h / 2 + 6]);
  /** Counted from the middle of the view, y up. */
  function local(e: MouseEvent): [number, number] {
    const r = el!.getBoundingClientRect();
    return [e.clientX - r.left - middle[0], middle[1] - (e.clientY - r.top)];
  }
  /** The view held at a spot, not farther from the focus than it reaches. */
  const held = (v: View, spot: [number, number], to: [number, number]) =>
    hold(v, spot, to, focus ? focus.body.pos : [0, 0, 0], focus ? 0.4 : 85);

  /** What the wheel zooms on. It stays the same while the cursor
   *  rests, or moves a little about the place it is at. */
  let aim: { x: number; y: number; on: Node | "middle" | null } | null = null;
  /** Where a node is, from the middle, y up. */
  function seenAt(n: Node): [number, number] {
    const q = scene!.project(n.pos);
    return [q.x - middle[0], middle[1] - q.y];
  }
  function aimed(e: MouseEvent): Node | "middle" | null {
    if (aim && Math.hypot(e.clientX - aim.x, e.clientY - aim.y) < 8) return aim.on;
    const labels = (scene?.labels ?? []).filter((l) => !l.away && (globe || !l.node.group));
    const [x, y] = local(e);
    const far = (n: Node) => {
      const [nx, ny] = seenAt(n);
      return Math.hypot(nx - x, ny - y);
    };
    const id = (e.target as HTMLElement).closest<HTMLElement>(".node")?.dataset.id;
    let on = (focus ? scene!.labels : labels).find((l) => l.id === id)?.node ?? null;
    if (!on && aim?.on && aim.on !== "middle" && far(aim.on) < 40) on = aim.on;
    if (!on) on = labels.filter((l) => far(l.node) < (l.weight === 1 ? 40 : 24)).sort((a, b) => far(a.node) - far(b.node))[0]?.node ?? null;
    aim = { x: e.clientX, y: e.clientY, on };
    return on;
  }
  /** Zoomed by `k` with what the cursor is at staying there. */
  function onCursor(v: View, k: number, at: [number, number]): View {
    const on = aim?.on ?? null;
    if (on && on !== "middle") return around(v, k, on.pos, seenAt(on));
    if (on) at = [0, 0];
    return held({ ...v, s: v.s * k }, under(v, ...at), at);
  }

  /** What is left to zoom (as a logarithm), and where the cursor is: a notch
   *  of the wheel is a glide, not a jump. */
  let glide = { left: 0, frame: 0, last: 0, at: null as [number, number] | null };
  function still() {
    cancelAnimationFrame(glide.frame);
    glide = { left: 0, frame: 0, last: 0, at: null };
  }
  const GLIDE = 55;
  /** On the middle of the view; with the wheel on what the cursor is at, in a
   *  system also where that is nothing. */
  function zoom(k: number, e?: MouseEvent) {
    if (!view) return;
    const now = performance.now();
    if (now < landing) {
      if (e && arrived && k < 1) landing = Math.max(landing, now + 350);
      return;
    }
    arrived = false;
    leave();
    cancelAnimationFrame(flight);
    if (e) aimed(e);
    else aim = null;
    const by = Math.log(k);
    glide.at = e ? local(e) : null;
    // The other way starts at once.
    glide.left = glide.left * by < 0 ? by : glide.left + by;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const all = glide.left;
      glide.left = 0;
      return step(Math.exp(all), glide.at);
    }
    if (glide.frame) return;
    glide.last = performance.now();
    glide.frame = requestAnimationFrame(on);
  }
  function on(now: number) {
    const part = Math.abs(glide.left) < 0.002 ? 1 : 1 - Math.exp(-Math.max(0, now - glide.last) / GLIDE);
    const by = glide.left * part;
    glide.left -= by;
    glide.last = now;
    glide.frame = 0;
    if (by) step(Math.exp(by), glide.at);
    if (glide.left) glide.frame = requestAnimationFrame(on);
  }
  function step(k: number, cursor: [number, number] | null) {
    if (!view) return;
    const open = goal(atlas, at, view, size).s;
    const s = view.s * k;
    if (k < 1 && s < open * LEAVE && !zoomedTo && (focus || pair || at.group)) {
      // From a planet's moons into its system without a jump, past its L1 and L2.
      if (pair || (focus && !globe && !at.group && !focus.body.up)) {
        zoomedTo = { sel: "" };
        // The wheel goes on as it was until the cursor moves.
        if (aim) aim.on = "middle";
      } else still();
      return onup();
    }
    // Moving the map and zooming go together; turning it is about the middle.
    const moving = !!drag && moved && drag.moves;
    const free = !focus && !(drag && moved && !drag.moves);
    const on = free && cursor && !moving ? aim?.on : null;
    const near = ahead(atlas, at, view, size, on === "middle" ? null : (on ?? null));
    const most = focus ? open * 5 : Math.max(open * 6, 4000, (near?.from ?? 0) * 1.2);
    const into = k > 1 && !drag ? inward() : null;
    if (into && s >= intoFrom(open, most, !focus && !pair)) {
      still();
      return oninto(into);
    }
    // At a body: what the cursor is at, and whether it is one of its own.
    const node = focus && k > 1 && !drag && cursor && aim?.on !== "middle" && aim?.on?.id !== (globe ? focus.body.id : "") ? (aim?.on ?? null) : null;
    const own = node && focus && (node.id === focus.body.id || node.up === focus.body.id) ? node : null;
    const down = k > 1 && !drag && !into && !zoomedTo ? below(atlas, at, node) : null;
    if (down && s >= open * (node ? 2.2 : 4)) {
      still();
      landing = performance.now() + 700;
      return ondown(down);
    }
    // Places still in one heap this close are looked through as a list.
    if (globe && node?.group && s >= most && scene?.labels.some((l) => l.id === node.id)) {
      still();
      return onpick(node);
    }
    const zoomed = { ...view, s: clamp(s, Math.min(view.s, open * (focus ? 0.4 : LEAST)), most) };
    let to: View;
    // Nothing to go into there: the panel opens it, and the view stays.
    const end = globe ? own : free && cursor && !moving && aim?.on !== "middle" ? aim?.on : null;
    if (k > 1 && !drag && !zoomedTo && end && end.id !== at.sel && !end.group && !isBody(end) && end.kind !== "marker" && !intoOf(end) && s >= intoFrom(open, most, !globe)) {
      zoomedTo = { sel: end.id, stays: true };
      onpick(end);
    }
    const by = zoomed.s / view.s;
    if (focus && k < 1 && !drag) to = homed(zoomed, view.s, open * 0.75, focus.body.pos);
    else if (focus && globe) to = own ? onto(view, by, own.pos, focus.body.pos, focus.body.radius / 1e6) : zoomed;
    else if (own) to = around(view, by, own.pos, seenAt(own));
    else if (moving && drag) to = held(zoomed, under(view, ...drag.now), drag.now);
    else if (free && cursor) to = onCursor(view, by, cursor);
    else to = held(zoomed, under(view, 0, 0), [0, 0]);
    view = focus || pair || at.group ? to : settled(to, view.s, open);
    // A drag goes on from here, not from where it began.
    if (drag) drag = { ...drag, x: drag.x + drag.by[0], y: drag.y + drag.by[1], by: [0, 0], from: view, spot: under(view, ...drag.now) };
    if (k > 1 && !drag && !into) arrive(near);
  }
  /** The place one is zooming in on that has an inside: what the cursor is at,
   *  else the picked one of this body. */
  function inward(): Node | null {
    const on = aim?.on;
    if (on && on !== "middle") return intoOf(on) ? on : null;
    const n = focus || pair ? atlas.nodes.get(at.sel) : null;
    return n && intoOf(n) ? n : null;
  }
  /** Close enough to a planet to be there: it opens, and comes to the middle. */
  function arrive(near: ReturnType<typeof ahead>, zoomedIn = true) {
    if (!view || !near || zoomedTo || view.s < near.from) return;
    if (zoomedIn || near.globe) {
      still();
      landing = performance.now() + (near.globe ? 700 : 450);
    }
    if (!near.globe) zoomedTo = { sel: near.planet.id, stays: !zoomedIn };
    onenter(near.planet);
  }

  const overPanel = (e: Event) => !!(e.target as HTMLElement).closest("[data-panel]");
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (overPanel(e)) return;
      e.preventDefault();
      zoom(Math.exp(-e.deltaY * 0.0016), e);
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  /** `now` is where the cursor is (from the middle, y up), `by` how far it has
   *  come since `x`, `y`. */
  let drag: { x: number; y: number; from: View; moves: boolean; spot: [number, number]; now: [number, number]; by: [number, number] } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    leave();
    if (overPanel(e) || !view) return;
    cancelAnimationFrame(flight);
    const now = local(e);
    drag = { x: e.clientX, y: e.clientY, from: view, moves: e.button === 2 || e.shiftKey, spot: under(view, ...now), now, by: [0, 0] };
  }
  function move(e: PointerEvent) {
    if (!drag || !e.buttons || !view) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    drag.now = local(e);
    drag.by = [dx, dy];
    if (!moved && Math.hypot(dx, dy) < 5) return;
    if (!moved) el?.setPointerCapture(e.pointerId);
    moved = true;
    const { from, spot, moves } = drag;
    if (moves && focus && globe) view = shift(from, dx, dy, focus.body.pos, focus.body.radius / 1e6);
    else if (moves) view = held(view, spot, drag.now);
    else view = { ...view, yaw: from.yaw + dx * 0.3, pitch: clamp(from.pitch + dy * 0.25, focus ? -85 : 6, 90) };
  }
  function up() {
    if (drag?.moves && moved && view) arrive(ahead(atlas, at, view, size), false);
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

  // ── In short, on hover ────────────────────────────────────────────────────
  let over = $state.raw<{ id: string; around: Box } | null>(null);
  let wait: ReturnType<typeof setTimeout> | undefined;
  function enter(e: Event, l: Label) {
    clearTimeout(wait);
    if (drag || l.half >= 60) return;
    const node = e.currentTarget as HTMLElement;
    const show = () => {
      if (!el || !node.isConnected) return;
      const from = el.getBoundingClientRect();
      const parts = [node, ...node.querySelectorAll<HTMLElement>(l.side ? ".name, .tags > span" : ".tags > span")].map((p) => p.getBoundingClientRect());
      const least = (f: (r: DOMRect) => number) => Math.min(...parts.map(f));
      const most = (f: (r: DOMRect) => number) => Math.max(...parts.map(f));
      over = { id: l.id, around: [least((r) => r.left) - from.left, least((r) => r.top) - from.top, most((r) => r.right) - from.left, most((r) => r.bottom) - from.top] };
    };
    // From one place straight to the next there is nothing to wait for.
    if (over) show();
    else wait = setTimeout(show, 180);
  }
  function leave() {
    clearTimeout(wait);
    over = null;
  }
  $effect(() => () => clearTimeout(wait));

  // ── The picture ───────────────────────────────────────────────────────────
  const keep = $derived(at.group?.nodes[0]?.kind === "rock" ? new Set(at.group.nodes.map((n) => n.id)) : null);
  const blocked = $derived<Box[]>([
    [w - covered, 0, w, h],
    [0, 0, ...corner],
    [0, h - 48, globe ? 250 : 560, h],
    [w - covered - 230, h - 52, w - covered, h],
  ]);
  const edge = $derived<Box>([corner[0] + 26, 34, w - covered - 84, h - 88]);
  /** Where the names and the tags were in the last picture. */
  const sides = new Map<string, Side>();
  const corners = new Map<string, Corner>();
  const scene = $derived(
    view && w && h && system.nodes.size
      ? sceneOf({ atlas, system, view, w, h, middle, sel: at.sel, kind, keep, marks, legs, blocked, edge, sides, corners })
      : null,
  );
  // The globe's real ground. It fades in over the made-up one when it comes
  // while one looks, and is simply there when it was read before.
  const seen = $derived(scene?.globe?.id ?? "");
  const ground = $derived(seen ? (relief(seen) ?? null) : null);
  let painter = $state.raw<ReliefPainter | null>(null);
  let shows = $state(0);
  $effect(() => {
    if (!seen) return;
    // Not for a body one only flies past.
    const t = setTimeout(() => onglobe(seen), 120);
    return () => clearTimeout(t);
  });
  let waited = "";
  $effect(() => {
    if (!ground) {
      waited = seen;
      shows = 0;
      return;
    }
    untrack(() => {
      if (!painter || painter.lost) painter = ReliefPainter.make();
    });
    if (waited !== seen || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      shows = 1;
      return;
    }
    const start = performance.now();
    let frame = requestAnimationFrame(function on(now) {
      shows = clamp((now - start) / 450, 0, 1);
      if (shows < 1) frame = requestAnimationFrame(on);
    });
    return () => cancelAnimationFrame(frame);
  });
  $effect(() => () => painter?.free());
  let inks: Inks | null = null;
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (scene) {
      sides.clear();
      corners.clear();
      for (const l of scene.labels) {
        if (l.side) sides.set(l.id, l.side);
        if (l.corner) corners.set(l.id, l.corner);
      }
    }
    if (!scene || !ctx || !canvas || !el) return;
    const dpr = window.devicePixelRatio || 1;
    const [cw, ch] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    const land = ground && painter && !painter.lost && shows ? { relief: ground, painter, shows } : null;
    paintSky(ctx, scene, at.sel, (inks ??= inksOf(el)), dpr, land);
  });

  const hovered = $derived(over && scene?.labels.find((l) => l.id === over?.id));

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
      class:away={l.away}
      class:hidden={l.half >= 60}
      class:on={l.id === at.sel}
      data-id={l.id}
      style="left: {(l.x - l.half).toFixed(1)}px; top: {(l.y - l.half).toFixed(1)}px; width: {(l.half * 2).toFixed(1)}px; height: {(l.half * 2).toFixed(1)}px; --gap: {l.gap.toFixed(1)}px; z-index: {l.layer}"
      aria-label={l.title}
      aria-pressed={l.id === at.sel}
      onclick={() => pick(l.node)}
      onpointerenter={(e) => enter(e, l)}
      onpointerleave={leave}
      onfocus={(e) => e.currentTarget.matches(":focus-visible") && enter(e, l)}
      onblur={leave}
    >
      <span class="name">{l.name}{#if l.note}<small>{l.note}</small>{/if}</span>
      {#if l.tags.length}
        <span class="tags" style="left: {l.badge[0].toFixed(1)}px; top: {l.badge[1].toFixed(1)}px">
          {#each l.tags as t (t.left)}
            <span style="left: {t.left}px"><LayerTag layer={t.layer} text={t.text} icon={t.icon} paths={t.paths} /></span>
          {/each}
        </span>
      {/if}
    </button>
  {/each}

  {#if over && hovered}
    <StarTip {lit} tip={tip(hovered.node, hovered.title, hovered.of)} around={over.around} room={[8, 8, w - covered - 8, h - 8]} />
  {/if}

  <StageFoot left={12} right={covered + 216} length={bar >= 0.99 ? gm(bar) : km(bar * 1e6)} width={view ? bar * view.s : 0}>
    {#each key as k (k.name)}<span><Glyph id={k.glyph} hue={k.hue} />{k.name}</span>{/each}
    <span
      ><svg class="mouse" viewBox="0 0 24 24" aria-hidden="true"
        ><path d="M12 2a6 6 0 0 1 6 6v8a6 6 0 0 1-12 0V8a6 6 0 0 1 6-6zM12 2v8M6 10h12" /><path class="button" d="M12.8 3.2A5 5 0 0 1 17 8v1.2h-4.2z" /></svg
      >Move</span
    >
  </StageFoot>
  <StageControls right={covered} whole="Show everything. Drag to turn, right drag or Shift and drag to move" onwhole={whole} onzoom={(k) => zoom(k)}>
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
  .node:not(.hidden):hover {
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
  }
  /* The name is part of the button, and so is what lies between. */
  .name::before {
    content: "";
    position: absolute;
    inset: -4px -6px;
  }
  .r .name::before {
    left: calc(var(--gap) * -1);
  }
  .l .name::before {
    right: calc(var(--gap) * -1);
  }
  .b .name::before {
    top: calc(var(--gap) * -1);
  }
  .t .name::before {
    bottom: calc(var(--gap) * -1);
  }
  .name small {
    font-size: 0.75rem;
    font-weight: normal;
    color: var(--accent);
  }
  .away .name small {
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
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
  /* No room for the name: hovering tells it. A globe fills the picture, and
     the panel names it. */
  .quiet .name,
  .hidden .name {
    display: none;
  }

  .tags {
    position: absolute;
    height: 18px;
  }
  .tags > span {
    position: absolute;
    top: 0;
  }
  .mouse .button {
    fill: var(--text);
    stroke: none;
  }
</style>
