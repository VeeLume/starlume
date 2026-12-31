<script lang="ts">
  // An ore as a small cube in its colour (ores.ts). As wide as its place, or
  // `size` pixels.
  let { hue, size = null }: { hue: string; size?: number | null } = $props();
</script>

<svg viewBox="2 1 16 18" style:--ore={hue} style:width={size === null ? "100%" : `${size}px`} aria-hidden="true">
  <path class="a" d="M10 1L18 6L10 10Z" />
  <path class="b" d="M10 1L2 6L10 10Z" />
  <path class="c" d="M2 6L2 14L10 10Z" />
  <path class="d" d="M18 6L18 14L10 10ZM2 14L10 19L10 10Z" />
  <path class="e" d="M18 14L10 19L10 10Z" />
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
</style>
