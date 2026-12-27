<script lang="ts">
  // The hologram of a place to look around: dragging turns it, with the right
  // button or Shift it moves, the wheel zooms on what the cursor is at.
  // Zoomed in on a way in, its floor plan opens; zoomed out past all of it,
  // one is back on the star map. The marks are buttons over the picture.
  import { onMount, untrack } from "svelte";
  import type { MapSiteView } from "$lib/bindings";
  import type { Hologram } from "$lib/maps/outside/draw";
  import { OUT, TILTS, axes, between, closer, lookOf, near, nearest, project, scale, shifted, whole, type Orbit, type Outside, type OutsideMark } from "$lib/maps/outside/model";
  import { clamp, type Vec } from "$lib/maps/star/vec";
  import SpotMark from "./SpotMark.svelte";
  import SpotMarks from "./SpotMarks.svelte";
  import StageControls from "./StageControls.svelte";
  import StageFoot from "./StageFoot.svelte";

  let {
    outside,
    marks,
    sel,
    over,
    covered,
    onpick,
    onopen,
    onleave,
  }: {
    outside: Outside;
    marks: OutsideMark[];
    /** The picked row of the panel, and the one pointed at. */
    sel: string;
    over: string;
    /** What the panel takes on the right, px. */
    covered: number;
    onpick: (row: string) => void;
    onopen: (site: MapSiteView) => void;
    onleave: () => void;
  } = $props();

  let el = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let w = $state(0);
  let h = $state(0);
  let orbit = $state.raw<Orbit | null>(null);
  let failed = $state(false);
  const free = $derived({ w: Math.max(200, w - covered), h });
  const middle = $derived<[number, number]>([free.w / 2, h / 2]);
  const all = $derived(whole(outside, free));

  // ── The picture ───────────────────────────────────────────────────────────
  let holo = $state.raw<Hologram | null>(null);
  onMount(() => {
    let gone = false;
    void import("$lib/maps/outside/draw")
      .then(({ Hologram, inkOf }) => {
        if (gone || !canvas || !el) return;
        const css = getComputedStyle(el);
        const ink = (name: string) => inkOf(css.getPropertyValue(name));
        holo = new Hologram(canvas, { dark: ink("--holo-dark"), lit: ink("--holo-lit"), line: ink("--holo-line") });
      })
      .catch((e) => {
        console.error("the hologram does not start", e);
        failed = true;
      });
    return () => {
      gone = true;
      holo?.dispose();
    };
  });
  $effect(() => {
    holo?.load(
      outside,
      marks.map((m) => m.at),
    );
  });
  /** Whether each mark is in sight, not behind the place. */
  let seen = $state.raw<boolean[]>([]);
  let looked = 0;
  let later: ReturnType<typeof setTimeout> | undefined;
  async function look() {
    looked = performance.now();
    const now = await holo?.sight();
    if (now) seen = now;
  }
  /** What the last picture shows. The marks stand by it, not by `orbit`, so
   *  they never move ahead of the place. */
  let drawn = $state.raw<{ orbit: Orbit; mid: [number, number]; h: number } | null>(null);
  function draw() {
    cancelAnimationFrame(frame);
    frame = 0;
    if (!holo || !orbit || !w || !h) return;
    holo.resize(w, h, window.devicePixelRatio || 1);
    holo.draw(lookOf(orbit, h, middle));
    drawn = { orbit, mid: middle, h };
    clearTimeout(later);
    if (performance.now() - looked > 200) void look();
    else later = setTimeout(look, 120);
  }
  // A picture already asked for is never put off: moving on every frame, it
  // would not come before the end.
  let frame = 0;
  const ask = () => void (frame ||= requestAnimationFrame(draw));
  $effect(() => {
    void [outside, marks, holo, w, h, middle];
    ask();
  });
  // What moves by itself draws in the frame it moves in.
  $effect(() => {
    if (orbit !== untrack(() => drawn?.orbit)) ask();
  });
  $effect(() => () => {
    cancelAnimationFrame(frame);
    cancelAnimationFrame(flight);
    cancelAnimationFrame(glide.frame);
    clearTimeout(later);
  });

  // ── Moving ────────────────────────────────────────────────────────────────
  let flight = 0;
  function fly(to: Orbit, ms = 700) {
    cancelAnimationFrame(flight);
    still();
    const from = orbit;
    if (!from || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      orbit = to;
      return;
    }
    const start = performance.now();
    const step = (now: number) => {
      const u = Math.min(1, Math.max(0, now - start) / ms);
      orbit = between(from, to, u);
      draw();
      if (u < 1) flight = requestAnimationFrame(step);
    };
    flight = requestAnimationFrame(step);
  }
  /** The wheel that led here does not zoom on until then, nor on out as long
   *  as it keeps turning. */
  let landing = 0;
  // One comes from far off, or out of a floor plan, which is then the picked
  // way in; another size of the window starts over.
  $effect(() => {
    void [outside, w, h];
    if (!w || !h || !holo) return;
    untrack(() => {
      const first = !orbit;
      const way = marks.find((m) => m.site?.id === sel);
      cancelAnimationFrame(flight);
      if (!first) return void (orbit = all);
      landing = performance.now() + 900;
      orbit = way ? near(all, way.at, outside) : { ...all, d: all.d * 2.6, yaw: all.yaw - 40 };
      fly(all, way ? 900 : 1100);
    });
  });
  export function goTo(m: OutsideMark | undefined) {
    if (m && orbit) fly(near(orbit, m.at, outside));
  }

  /** From the middle of the picture, y down. */
  function local(e: MouseEvent): [number, number] {
    const r = el!.getBoundingClientRect();
    return [e.clientX - r.left - middle[0], e.clientY - r.top - middle[1]];
  }
  /** What is under the cursor: a mark, else the spot as far as the middle. It
   *  stays the same while the cursor rests. */
  let aim: { x: number; y: number; at: Vec; on: OutsideMark | null; from: [number, number] } | null = null;
  function aimed(e: MouseEvent) {
    if (!orbit || (aim && Math.hypot(e.clientX - aim.x, e.clientY - aim.y) < 8)) return;
    const id = (e.target as HTMLElement).closest<HTMLElement>(".spot")?.dataset.id;
    const m = marks.find((x) => x.id === id);
    const [x, y] = local(e);
    const [r, u] = axes(orbit);
    const k = 1 / scale(orbit, h);
    const at = m?.at ?? (orbit.c.map((c, i) => c + (r[i] * x - u[i] * y) * k) as Vec);
    aim = { x: e.clientX, y: e.clientY, at, on: m ?? null, from: [x, y] };
  }
  let glide = { left: 0, frame: 0, last: 0 };
  function still() {
    cancelAnimationFrame(glide.frame);
    glide = { left: 0, frame: 0, last: 0 };
  }
  function zoom(k: number, e?: MouseEvent) {
    if (!orbit) return;
    const now = performance.now();
    if (now < landing) {
      if (e && k < 1) landing = Math.max(landing, now + 350);
      return;
    }
    cancelAnimationFrame(flight);
    if (e) aimed(e);
    else aim = null;
    const by = Math.log(k);
    // The other way starts at once.
    glide.left = glide.left * by < 0 ? by : glide.left + by;
    if (glide.frame) return;
    glide.last = performance.now();
    glide.frame = requestAnimationFrame(on);
  }
  function on(now: number) {
    const part = Math.abs(glide.left) < 0.002 ? 1 : 1 - Math.exp(-Math.max(0, now - glide.last) / 55);
    const by = glide.left * part;
    glide = { left: glide.left - by, frame: 0, last: now };
    if (by) step(Math.exp(by));
    draw();
    if (glide.left) glide.frame = requestAnimationFrame(on);
  }
  /** How far the wheel has turned since it came no closer (as a logarithm). */
  let past = 0;
  function step(k: number) {
    if (!orbit) return;
    past = k > 1 && orbit.d <= nearest(outside) * 1.001 ? past + Math.log(k) : 0;
    const d = orbit.d / k;
    if (k < 1 && d > all.d * OUT) {
      still();
      return onleave();
    }
    const way = k > 1 && !drag ? inward() : null;
    if (way?.site && d < outside.radius * 0.45) {
      still();
      return onopen(way.site);
    }
    const least = nearest(outside);
    if (k > 1) orbit = closer(orbit, k, drag ? null : (aim?.at ?? null), [least, Infinity]);
    else {
      // Farther off it comes back to the middle, where one leaves it.
      const back = d >= all.d ? 1 : clamp((d - orbit.d) / (all.d - orbit.d), 0, 1);
      orbit = { ...orbit, d, c: orbit.c.map((c, i) => c + (all.c[i] - c) * back) as Vec };
    }
    if (drag) drag = { ...drag, x: drag.now[0], y: drag.now[1], from: orbit };
  }
  /** The way in one is zooming in on: what the cursor is on, else, closer to
   *  the place, what is beside it, and as close as it goes the nearest. */
  function inward(): OutsideMark | null {
    if (!orbit || aim?.on) return aim?.on?.site ? aim.on : null;
    if (past > 0.4) {
      const { c } = orbit;
      const off = (m: OutsideMark) => Math.hypot(...m.at.map((x, i) => x - c[i]));
      return marks.filter((m) => m.site).sort((a, b) => off(a) - off(b))[0] ?? null;
    }
    if (orbit.d > outside.radius * 0.45) return null;
    const [o, [x, y]] = [orbit, aim?.from ?? [0, 0]];
    const far = (m: OutsideMark) => {
      const p = project(o, h, m.at);
      return p ? Math.hypot(p.x - x, p.y - y) : Infinity;
    };
    return marks.filter((m) => m.site && far(m) < 120).sort((a, b) => far(a) - far(b))[0] ?? null;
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
  let drag: { x: number; y: number; now: [number, number]; from: Orbit; moves: boolean } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    if (overPanel(e) || !orbit) return;
    cancelAnimationFrame(flight);
    aim = null;
    drag = { x: e.clientX, y: e.clientY, now: [e.clientX, e.clientY], from: orbit, moves: e.button === 2 || e.shiftKey };
  }
  function move(e: PointerEvent) {
    if (!drag || !e.buttons) return;
    drag.now = [e.clientX, e.clientY];
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!moved && Math.hypot(dx, dy) < 5) return;
    if (!moved) el?.setPointerCapture(e.pointerId);
    moved = true;
    const { from } = drag;
    orbit = drag.moves ? shifted(from, dx, dy, h, outside) : { ...from, yaw: from.yaw - dx * 0.3, pitch: clamp(from.pitch + dy * 0.25, ...TILTS) };
  }
  function up() {
    drag = null;
    // The click that ends a drag comes right after this and picks nothing.
    setTimeout(() => (moved = false));
  }
  function pick(m: OutsideMark) {
    if (moved) return;
    if (m.site) onopen(m.site);
    else {
      if (m.row !== sel) onpick(m.row);
      goTo(m);
    }
  }

  // ── The marks ─────────────────────────────────────────────────────────────
  const placed = $derived.by(() => {
    const now = drawn;
    return (p: Vec) => {
      const q = now && project(now.orbit, now.h, p);
      return q && { x: q.x + now.mid[0], y: q.y + now.mid[1] };
    };
  });

  const LENGTHS = [5000, 2000, 1000, 500, 200, 100, 50, 20, 10];
  const px = $derived(drawn ? scale(drawn.orbit, drawn.h) : 1);
  const bar = $derived(LENGTHS.find((m) => m * px <= 120) ?? 5);
  const has = (k: OutsideMark["kind"]) => marks.some((m) => m.kind === k);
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
  {#if failed}<p class="failed">The 3D view does not start on this computer.</p>{/if}
  <SpotMarks {marks} {seen} {sel} {over} room={[w - covered, h]} at={placed} onpick={pick} />

  <StageFoot left={12} right={covered + 126} length={bar >= 1000 ? `${bar / 1000} km` : `${bar} m`} width={drawn ? bar * px : 0}>
    {#if has("hangar")}<span><SpotMark kind="hangar" key />Hangar</span>{/if}
    {#if has("pad")}<span><SpotMark kind="pad" key />Landing pad</span>{/if}
    {#if has("docking")}<span><SpotMark kind="docking" key />Docking port</span>{/if}
  </StageFoot>
  <StageControls right={covered} whole="Show all of it. Drag to turn, right drag or Shift and drag to move" onwhole={() => fly(all)} onzoom={(k) => zoom(k)} />
</div>

<style>
  .stage {
    --holo-dark: color-mix(in srgb, var(--hue-sky) 9%, var(--bg-sunk));
    --holo-lit: color-mix(in srgb, var(--hue-sky) 68%, var(--bg-sunk));
    --holo-line: color-mix(in srgb, var(--hue-sky) 55%, var(--text-strong));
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
  .failed {
    position: absolute;
    left: 0;
    right: 344px;
    top: 45%;
    text-align: center;
    color: var(--text-dim);
  }
</style>
