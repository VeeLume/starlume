<script lang="ts">
  // One piece of the overlay on its soft shade, at its place (px of the screen
  // it stands on) and as large as it is there. It says where it stands, so that
  // the shade can follow how bright the game is behind it (overlay_glass.rs).
  import "./glass.css";
  import type { Snippet } from "svelte";
  import type { SpotId } from "./spots";

  let {
    id,
    place,
    dark = 0,
    width,
    mid = false,
    faded = false,
    picked = false,
    label,
    role,
    onbox,
    ondown,
    onnudge,
    children,
  }: {
    id: SpotId;
    place: { left: number; top: number; s: number };
    /** How bright the game is behind it, 0 to 1. */
    dark?: number;
    /** Of the reference screen; without it as wide as what it holds. */
    width?: number;
    /** `left` is its middle. */
    mid?: boolean;
    faded?: boolean;
    /** The Overlay page's picked one, which can be dragged. */
    picked?: boolean;
    label: string;
    role?: "alert";
    onbox?: (id: SpotId, box: DOMRect | null) => void;
    ondown?: (id: SpotId, e: PointerEvent) => void;
    /** The arrow keys, px of the reference screen. */
    onnudge?: (id: SpotId, dx: number, dy: number) => void;
    children: Snippet;
  } = $props();

  const KEYS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  function onkeydown(e: KeyboardEvent) {
    const to = KEYS[e.key];
    if (!to || !onnudge) return;
    e.preventDefault();
    const by = e.shiftKey ? 40 : 4;
    onnudge(id, to[0] * by, to[1] * by);
  }

  let el = $state<HTMLElement>();
  $effect(() => {
    if (!el || !onbox) return;
    const [box, tell] = [el, onbox];
    void [place.left, place.top, place.s];
    const say = () => tell(id, box.getBoundingClientRect());
    say();
    const sizes = new ResizeObserver(say);
    sizes.observe(box);
    return () => {
      sizes.disconnect();
      tell(id, null);
    };
  });
</script>

<!-- Only the Overlay page's picture has them: a piece is dragged there, or
     moved with the arrow keys. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_no_noninteractive_tabindex -->
<section
  bind:this={el}
  class="ov-glass"
  class:mid
  class:faded
  class:drag={!!ondown}
  class:picked
  aria-label={label}
  {role}
  style:left="{place.left}px"
  style:top="{place.top}px"
  style:width={width ? `${width * place.s}px` : null}
  style:--s={place.s}
  style:--dark={dark}
  tabindex={onnudge ? 0 : undefined}
  onpointerdown={ondown ? (e) => ondown(id, e) : undefined}
  onkeydown={onnudge ? onkeydown : undefined}
>
  {@render children()}
</section>

<style>
  .drag {
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  /* On a picture of a wide screen a piece is only a few px high. */
  .drag::after {
    content: "";
    position: absolute;
    inset: -10px;
  }
  .picked {
    outline: 2px solid var(--primary);
    outline-offset: 5px;
    border-radius: 4px;
  }
</style>
