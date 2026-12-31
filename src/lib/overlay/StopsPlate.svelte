<script lang="ts">
  // How far the ship flies until it stands: the side that takes the least, and
  // the ship from above with the way at each side it flies ahead with. Sizes as
  // in glass.css.
  import type { Stops } from "$lib/bindings";
  import { far } from "$lib/maps/star/flight";
  import { bestOf, sidesOf, soonest, type Side } from "./stops";

  let { view, sides = true }: { view: Stops; sides?: boolean } = $props();

  const best = $derived(soonest(view));
  const lead = $derived(bestOf(view));
  const figures = $derived(sidesOf(view));
</script>

{#snippet figure(side: Side, label: string)}
  <b class="f-{side}" class:best={best.includes(side)} aria-label={label}>{figures[side]}</b>
{/snippet}
{#snippet arrow(down: boolean)}
  <svg class="ud" class:turned={down} viewBox="0 0 12 12" aria-hidden="true"><path d="M6 1 11 7H7.6V11H4.4V7H1z" /></svg>
{/snippet}

<div class="top"><span class="ov-lead small ov-accent">{far(lead.way)}</span><small>{lead.word}</small></div>
{#if sides}
  <div class="ship">
    <span class="up">{@render arrow(false)}{@render figure("top", "Upwards")}</span>
    {@render figure("nose", "Nose first")}
    <span class="down">{@render arrow(true)}{@render figure("bottom", "Downwards")}</span>
    {@render figure("left", "Left side first")}
    <svg class="hull" viewBox="0 0 40 48" aria-hidden="true"><path d="M20 2 L26 20 L38 34 L38 39 L25 36 L23 45 L17 45 L15 36 L2 39 L2 34 L14 20 Z" /></svg>
    {@render figure("right", "Right side first")}
    {@render figure("tail", "Tail first")}
  </div>
{/if}

<style>
  .top {
    display: flex;
    align-items: baseline;
    gap: calc(var(--s) * 10px);
    padding: calc(var(--s) * 14px) calc(var(--s) * 18px) 0;
  }
  .ship {
    display: grid;
    grid-template: "up nose down" "left hull right" ". tail ." / 1fr calc(var(--s) * 46px) 1fr;
    align-items: center;
    justify-items: center;
    row-gap: calc(var(--s) * 2px);
    margin: calc(var(--s) * 8px) calc(var(--s) * 18px) calc(var(--s) * 14px);
    font: 700 calc(var(--s) * 19px) / 1.3 var(--font-display);
    color: color-mix(in srgb, var(--foreground) 82%, transparent);
  }
  .best {
    color: var(--primary-text);
  }
  .f-nose {
    grid-area: nose;
  }
  .f-tail {
    grid-area: tail;
  }
  .f-left {
    grid-area: left;
  }
  .f-right {
    grid-area: right;
  }
  .hull {
    grid-area: hull;
    height: calc(var(--s) * 50px);
    fill: color-mix(in srgb, var(--foreground) 24%, transparent);
    stroke: color-mix(in srgb, var(--foreground) 70%, transparent);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .up,
  .down {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 5px);
  }
  .up {
    grid-area: up;
    justify-self: start;
  }
  .down {
    grid-area: down;
    justify-self: end;
  }
  .ud {
    width: calc(var(--s) * 13px);
    height: calc(var(--s) * 13px);
    fill: currentColor;
  }
  .turned {
    transform: rotate(180deg);
  }
</style>
