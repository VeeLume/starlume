<script lang="ts">
  // A material in its colour (`$lib/ores`): an ore as a small cube, a gem mined
  // by hand as a crystal. Only its outline where there is too little of it. As
  // wide as its place, or `size` pixels.
  let { hue, size = null, gem = false, outline = false }: { hue: string; size?: number | null; gem?: boolean; outline?: boolean } = $props();
</script>

<svg viewBox={gem ? "3 0 14 24" : "2 1 16 18"} class:hollow={outline} style:--ore={hue} style:width={size === null ? "100%" : `${size}px`} aria-hidden="true">
  {#if gem}
    <path class="a" d="M10 1L16 7L10 9Z" />
    <path class="b" d="M10 1L4 7L10 9Z" />
    <path class="c" d="M4 7L10 9L10 23L4 17Z" />
    <path class="e" d="M16 7L10 9L10 23L16 17Z" />
  {:else}
    <path class="a" d="M10 1L18 6L10 10Z" />
    <path class="b" d="M10 1L2 6L10 10Z" />
    <path class="c" d="M2 6L2 14L10 10Z" />
    <path class="d" d="M18 6L18 14L10 10ZM2 14L10 19L10 10Z" />
    <path class="e" d="M18 14L10 19L10 10Z" />
  {/if}
</svg>

<style>
  svg {
    display: block;
    flex: none;
    height: auto;
    overflow: visible;
  }
  .a {
    fill: color-mix(in oklab, var(--ore) 92%, var(--foreground));
  }
  .b {
    fill: var(--ore);
  }
  .c {
    fill: color-mix(in oklab, var(--ore) 78%, var(--sunk));
  }
  .d {
    fill: color-mix(in oklab, var(--ore) 60%, var(--sunk));
  }
  .e {
    fill: color-mix(in oklab, var(--ore) 42%, var(--sunk));
  }
  .hollow path {
    fill: none;
    stroke: color-mix(in oklab, var(--ore) 75%, var(--background));
    stroke-width: 1;
    stroke-linejoin: round;
  }
</style>
