<script lang="ts">
  // The Overlay page's preview of the thirst and hunger layer: the chips at
  // their spot over an example frame of the game.
  import NeedsStrip from "./NeedsStrip.svelte";
  import { EXAMPLE, REF, SPOT } from "./needs";

  let { on }: { on: boolean } = $props();

  /** The lower left of the screen, about twice as large as the whole would be. */
  const VIEW = { x: 0, y: 960, w: 1200, h: 480 };
  let width = $state(880);
  const k = $derived(width / VIEW.w);
</script>

<div class="game" bind:clientWidth={width} style:height="{VIEW.h * k}px" style:--s={k}>
  <img src="/overlay/mining-example.jpg" alt="The lower left of a cockpit" style:left="{-VIEW.x * k}px" style:top="{-VIEW.y * k}px" style:width="{REF.w * k}px" style:height="{REF.h * k}px" />
  {#if on}
    <NeedsStrip view={EXAMPLE} left={(SPOT.x - VIEW.x) * k} top={(SPOT.y - VIEW.y) * k} />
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
