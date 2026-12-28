<script lang="ts">
  // A part of an example frame of the game for the Overlay page's previews,
  // with a layer drawn over it at its spot.
  import type { Snippet } from "svelte";
  import { REF } from "./needs";

  let {
    view,
    alt,
    on,
    over,
  }: {
    /** The part of the 2560x1440 screen it shows. */
    view: { x: number; y: number; w: number; h: number };
    alt: string;
    on: boolean;
    /** Gets where a spot of the screen is in the preview. */
    over: Snippet<[(x: number, y: number) => { left: number; top: number }]>;
  } = $props();

  let width = $state(880);
  const k = $derived(width / view.w);
  const at = (x: number, y: number) => ({ left: (x - view.x) * k, top: (y - view.y) * k });
</script>

<div class="game" bind:clientWidth={width} style:height="{view.h * k}px" style:--s={k}>
  <img src="/overlay/mining-example.jpg" {alt} style:left="{-view.x * k}px" style:top="{-view.y * k}px" style:width="{REF.w * k}px" style:height="{REF.h * k}px" />
  {#if on}
    {@render over(at)}
  {:else}
    <span class="off">Nothing over the game</span>
  {/if}
</div>

<style>
  .game {
    position: relative;
    width: 100%;
    overflow: hidden;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-sunk);
  }
  img {
    position: absolute;
    display: block;
    max-width: none;
  }
  .off {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    padding: 8px 12px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-dim);
  }
</style>
