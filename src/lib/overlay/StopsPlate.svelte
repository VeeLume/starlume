<script lang="ts">
  // The ship from above, with how far it flies until it stands at the side it
  // flies ahead with; up and down stand apart. Sized in px of a 2560x1440
  // screen times --s, which the host sets.
  import type { Stops } from "$lib/bindings";
  import { far } from "$lib/maps/star/flight";
  import { ArrowDown, ArrowUp } from "lucide-svelte";
  import { soonest, SPOT, type Side } from "./stops";

  let { view, left, top }: { view: Stops; left: number; top: number } = $props();

  const best = $derived(soonest(view));
</script>

{#snippet figure(side: Side, label: string)}
  <b class="f-{side}" class:best={best.includes(side)} aria-label={label}>{far(view[side])}</b>
{/snippet}

<section class="plate" aria-label="Stopping distance" style:left="{left}px" style:top="{top}px" style:--w={SPOT.w}>
  <span class="title">Stops in</span>
  {@render figure("nose", "Nose first")}
  {@render figure("left", "Left side first")}
  <svg class="ship" viewBox="0 0 40 48" aria-hidden="true"><path d="M20 2 L26 20 L38 34 L38 39 L25 36 L23 45 L17 45 L15 36 L2 39 L2 34 L14 20 Z" /></svg>
  {@render figure("right", "Right side first")}
  {@render figure("tail", "Tail first")}
  <span class="up"><i><ArrowUp /></i>{@render figure("top", "Upwards")}</span>
  <span class="down"><i><ArrowDown /></i>{@render figure("bottom", "Downwards")}</span>
</section>

<style>
  .plate {
    position: absolute;
    box-sizing: border-box;
    width: calc(var(--s) * var(--w) * 1px);
    display: grid;
    grid-template-columns: 1fr calc(var(--s) * 40px) 1fr;
    grid-template-rows: calc(var(--s) * 28px) calc(var(--s) * 56px) calc(var(--s) * 28px) calc(var(--s) * 36px);
    grid-template-areas: "title nose ." "left ship right" ". tail ." "up up down";
    align-items: center;
    justify-items: center;
    padding: calc(var(--s) * 10px) calc(var(--s) * 14px);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border-radius: calc(var(--s) * 10px);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 19px);
    white-space: nowrap;
    pointer-events: none;
  }
  .title {
    grid-area: title;
    justify-self: start;
    font-family: var(--font-body);
    font-size: calc(var(--s) * 16px);
    color: var(--text-dim);
  }
  b {
    font-weight: 500;
  }
  b.best {
    color: var(--primary-text);
    font-weight: 600;
  }
  .f-nose {
    grid-area: nose;
  }
  .f-tail {
    grid-area: tail;
  }
  .f-left {
    grid-area: left;
    justify-self: end;
    margin-right: calc(var(--s) * 10px);
  }
  .f-right {
    grid-area: right;
    justify-self: start;
    margin-left: calc(var(--s) * 10px);
  }
  .ship {
    grid-area: ship;
    height: calc(var(--s) * 48px);
    fill: color-mix(in srgb, var(--text) 22%, transparent);
    stroke: var(--text-dim);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .up,
  .down {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 6px);
    align-self: end;
  }
  .up {
    grid-area: up;
    justify-self: start;
  }
  .down {
    grid-area: down;
    justify-self: end;
  }
  i {
    width: calc(var(--s) * 16px);
    height: calc(var(--s) * 16px);
    color: var(--text-dim);
  }
  i :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
