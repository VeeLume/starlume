<script lang="ts">
  // The middle of the Overlay page: a screen of the game, the player's own or
  // an example, with what is up at such a moment, where a piece is dragged to
  // its place, and below it the picked piece as large as it is in the game,
  // where it is dragged the last bit.
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { Segmented } from "@veelume/ui";
  import type { AppSettings, OverlayPicture } from "$lib/bindings";
  import { darkOf, lightMeter } from "./light";
  import Overlay from "./Overlay.svelte";
  import { isOn, type PieceId, spotFor } from "./pieces";
  import { example, type Moment, MOMENTS } from "./shown";
  import { dragged, type Places, REF, refScreen, type SpotId, spotOf, SPOTS } from "./spots";

  let {
    piece,
    settings,
    saved,
    picture,
    moment = $bindable("way"),
    onpick,
    onplace,
  }: {
    piece: PieceId;
    settings: AppSettings;
    /** Where the pieces stand in the picked ship. */
    saved: Places;
    /** Null: the example. */
    picture: OverlayPicture | null;
    /** Which of the course's moments the example shows. */
    moment?: Moment;
    onpick: (id: SpotId) => void;
    /** Its new place, px of the reference screen. */
    onplace: (id: SpotId, at: [number, number]) => Promise<void>;
  } = $props();

  const src = $derived(picture ? `${convertFileSrc(picture.path)}?v=${picture.at}` : "/overlay/mining-example.jpg");
  const alt = $derived(picture ? "Your game" : "A mining cockpit in the game");
  /** The player's screen. */
  const size = $derived(picture ? { w: picture.width, h: picture.height } : REF);
  const spot = $derived(spotFor(piece));
  const shown = $derived(example(piece, settings, moment));
  const on = $derived(isOn(piece, settings));

  let width = $state(0);
  let real = $state({ w: 0, h: 0 });
  let ratio = $state(1);

  // Dragged or moved by key, before it is saved.
  let moving = $state<{ id: SpotId; at: [number, number] } | null>(null);
  const places = $derived.by(() => {
    if (!moving) return saved;
    return { ...saved, [moving.id]: { at: moving.at, size: saved[moving.id]?.size ?? "normal" } };
  });
  async function save() {
    const m = moving;
    if (!m) return;
    await onplace(m.id, m.at);
    if (moving === m) moving = null;
  }

  /** On the whole screen, or on the cut-out, which then stands still. */
  function ondown(id: SpotId, e: PointerEvent, high: number, still = false) {
    if (e.button !== 0) return;
    onpick(id);
    if (still) held = cut;
    const [x, y, from, of] = [e.clientX, e.clientY, places, size];
    const k = REF.h / high;
    const move = (v: PointerEvent) => {
      moving = { id, at: dragged(id, from, (v.clientX - x) * k, (v.clientY - y) * k, of) };
    };
    // The browser would drag the picture or marked text, and end ours.
    const never = (v: Event) => v.preventDefault();
    const up = () => {
      window.removeEventListener("dragstart", never);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      held = null;
      void save();
    };
    window.addEventListener("dragstart", never);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }
  let settle: ReturnType<typeof setTimeout> | undefined;
  function onnudge(id: SpotId, dx: number, dy: number) {
    onpick(id);
    moving = { id, at: dragged(id, places, dx, dy, size) };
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
      const b = box(id, refScreen(size));
      return darkOf(meter!(b.x, b.y, b.w, b.h));
    };
    return Object.fromEntries((Object.keys(SPOTS) as SpotId[]).map((id) => [id, of(id)]));
  });

  // The cut-out: a screen pixel of the game is one of this screen, and it stays
  // inside the picture however close to an edge the piece stands.
  const full = $derived({ w: size.w / ratio, h: size.h / ratio });
  let held = $state<{ x: number; y: number } | null>(null);
  const cut = $derived.by(() => {
    if (held) return held;
    const b = box(spot, full);
    const keep = (at: number, size: number, win: number, all: number) => Math.round(Math.max(0, Math.min(at - (win - size) / 2, all - win)));
    return { x: keep(b.x, b.w, real.w, full.w), y: keep(b.y, b.h, real.h, full.h) };
  });
</script>

<svelte:window bind:devicePixelRatio={ratio} />

<div class="middle">
  <div class="game" style:--shape={size.w / size.h} bind:clientWidth={width}>
    <img {src} {alt} crossorigin="anonymous" onload={(e) => (meter = lightMeter(e.currentTarget as HTMLImageElement))} />
    {#if width}
      {@const high = (width * size.h) / size.w}
      <Overlay {shown} {settings} {places} screen={{ w: width, h: high }} {dark} picked={spot} ondown={(id, e) => ondown(id, e, high)} {onnudge} />
    {/if}
    {#if !on}<span class="off">Not over the game</span>{/if}
  </div>
  <div class="between">
    <p>As large as in the game at {size.w} × {size.h}</p>
    {#if piece === "course"}
      <Segmented label="Moment shown" options={MOMENTS} value={moment} onchange={(v) => (moment = v as Moment)} />
    {/if}
  </div>
  <div class="real" bind:clientWidth={real.w} bind:clientHeight={real.h}>
    <div class="cut" class:glide={!moving} style:width="{full.w}px" style:height="{full.h}px" style:left="{-cut.x}px" style:top="{-cut.y}px">
      <img {src} alt="" />
      <Overlay {shown} {settings} {places} screen={full} {dark} only={spot} ondown={(id, e) => ondown(id, e, full.h, true)} />
    </div>
    {#if !on}<span class="off">Not over the game</span>{/if}
  </div>
</div>

<style>
  .middle {
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: 1;
    min-width: 0;
    min-height: 0;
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
    align-self: center;
    width: min(100%, 62cqh * var(--shape));
    aspect-ratio: var(--shape);
  }
  .real {
    flex: 1;
    min-height: 260px;
  }
  .cut {
    position: absolute;
  }
  .cut.glide {
    transition: left 0.15s, top 0.15s;
  }
  @media (prefers-reduced-motion: reduce) {
    .cut.glide {
      transition: none;
    }
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
  }
  /* As high without the moments: the picture below stays where it is. */
  .between {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: calc(var(--control) + 4px);
  }
  p {
    margin: 0;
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
