<script lang="ts">
  // The middle of the Overlay page: an example screen of the game with what is
  // up at such a moment, where a piece is dragged to its place, and below it
  // the picked piece as large as it is in the game.
  import type { AppSettings } from "$lib/bindings";
  import { darkOf, lightMeter } from "./light";
  import Overlay from "./Overlay.svelte";
  import { isOn, type PieceId, spotFor } from "./pieces";
  import { example } from "./shown";
  import { dragged, REF, type SpotId, spotOf, SPOTS } from "./spots";

  let {
    piece,
    settings,
    onpick,
    onplace,
  }: {
    piece: PieceId;
    settings: AppSettings;
    onpick: (id: SpotId) => void;
    /** Its new place, px of the reference screen. */
    onplace: (id: SpotId, at: [number, number]) => Promise<void>;
  } = $props();

  const IMAGE = "/overlay/mining-example.jpg";
  const spot = $derived(spotFor(piece));
  const shown = $derived(example(piece, settings));
  const on = $derived(isOn(piece, settings));

  let width = $state(0);
  let real = $state({ w: 0, h: 0 });
  let ratio = $state(1);

  // Dragged or moved by key, before it is saved.
  let moving = $state<{ id: SpotId; at: [number, number] } | null>(null);
  const places = $derived.by(() => {
    if (!moving) return settings.overlay_places;
    const size = settings.overlay_places[moving.id]?.size ?? "normal";
    return { ...settings.overlay_places, [moving.id]: { at: moving.at, size } };
  });
  async function save() {
    const m = moving;
    if (!m) return;
    await onplace(m.id, m.at);
    if (moving === m) moving = null;
  }

  function ondown(id: SpotId, e: PointerEvent) {
    if (e.button !== 0) return;
    onpick(id);
    const [x, y, from] = [e.clientX, e.clientY, places];
    const k = REF.w / width;
    const move = (v: PointerEvent) => {
      moving = { id, at: dragged(id, from, (v.clientX - x) * k, (v.clientY - y) * k) };
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      void save();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }
  let settle: ReturnType<typeof setTimeout> | undefined;
  function onnudge(id: SpotId, dx: number, dy: number) {
    onpick(id);
    moving = { id, at: dragged(id, places, dx, dy) };
    clearTimeout(settle);
    settle = setTimeout(() => void save(), 400);
  }

  /** A piece's box on a screen. */
  function box(id: SpotId, screen: { w: number; h: number }) {
    const p = spotOf(id, places, screen);
    const [w, h] = [SPOTS[id].w * p.s, SPOTS[id].h * p.s];
    return { x: p.left - (id === "warnings" ? w / 2 : 0), y: p.top, w, h };
  }

  // The shade follows the picture as it follows the game.
  let meter = $state.raw<ReturnType<typeof lightMeter> | null>(null);
  const dark = $derived.by(() => {
    if (!meter || !settings.overlay_dark) return {};
    const of = (id: SpotId) => {
      const b = box(id, REF);
      return darkOf(meter!(b.x, b.y, b.w, b.h));
    };
    return Object.fromEntries((Object.keys(SPOTS) as SpotId[]).map((id) => [id, of(id)]));
  });

  // The cut-out: a screen pixel of the game is one of this screen, and it stays
  // inside the picture however close to an edge the piece stands.
  const full = $derived({ w: REF.w / ratio, h: REF.h / ratio });
  const cut = $derived.by(() => {
    const b = box(spot, full);
    const keep = (at: number, size: number, win: number, all: number) => Math.round(Math.max(0, Math.min(at - (win - size) / 2, all - win)));
    return { x: keep(b.x, b.w, real.w, full.w), y: keep(b.y, b.h, real.h, full.h) };
  });
</script>

<svelte:window bind:devicePixelRatio={ratio} />

<div class="middle">
  <div class="game" bind:clientWidth={width}>
    <img src={IMAGE} alt="A mining cockpit in the game" onload={(e) => (meter = lightMeter(e.currentTarget as HTMLImageElement))} />
    {#if width}
      <Overlay {shown} {settings} {places} screen={{ w: width, h: (width * 9) / 16 }} {dark} picked={spot} {ondown} {onnudge} />
    {/if}
    {#if !on}<span class="off">Not over the game</span>{/if}
  </div>
  <p>As large as in the game at 2560 × 1440</p>
  <div class="real" bind:clientWidth={real.w} bind:clientHeight={real.h}>
    <div class="cut" style:width="{full.w}px" style:height="{full.h}px" style:left="{-cut.x}px" style:top="{-cut.y}px">
      <img src={IMAGE} alt="" />
      <Overlay {shown} {settings} {places} screen={full} {dark} only={spot} />
    </div>
    {#if !on}<span class="off">Not over the game</span>{/if}
  </div>
</div>

<style>
  .middle {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
    padding-top: 8px;
  }
  .game,
  .real {
    position: relative;
    overflow: hidden;
    border-radius: var(--radius-lg);
    background: var(--sunk);
  }
  .game {
    flex: none;
    aspect-ratio: 16 / 9;
  }
  .real {
    flex: 1;
    min-height: 260px;
  }
  .cut {
    position: absolute;
    pointer-events: none;
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
  }
  p {
    margin: 4px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .off {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    padding: 9px 14px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg) 86%, transparent);
    color: var(--text-dim);
  }
</style>
