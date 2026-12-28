<script lang="ts">
  // The Overlay page's preview of the navigation layer: the plate at its
  // spot over an example frame of the game.
  import type { OverlayNavSettings } from "$lib/bindings";
  import NavPlate from "./NavPlate.svelte";
  import { EXAMPLE, REF, SPOT } from "./plate";

  let { settings, on }: { settings: OverlayNavSettings; on: boolean } = $props();

  /** The lower middle of the screen, twice as large as the whole would be. */
  const VIEW = { x: 640, y: 800, w: 1280, h: 600 };
  let width = $state(880);
  const k = $derived(width / VIEW.w);
</script>

<div class="game" bind:clientWidth={width} style:height="{VIEW.h * k}px" style:--s={k}>
  <img src="/overlay/mining-example.jpg" alt="A cockpit over the ground of a moon" style:left="{-VIEW.x * k}px" style:top="{-VIEW.y * k}px" style:width="{REF.w * k}px" style:height="{REF.h * k}px" />
  {#if on}
    <NavPlate view={EXAMPLE} hidden={settings.hidden ?? []} left={(SPOT.x - VIEW.x) * k} top={(SPOT.y - VIEW.y) * k} width={SPOT.w * k} />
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
