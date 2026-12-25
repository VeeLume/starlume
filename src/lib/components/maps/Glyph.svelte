<script lang="ts">
  // One of the map's symbols, in a list or the key.
  import { GLYPH, type GlyphId } from "$lib/maps/star/glyphs";

  let { id, hue = "--text-dim" }: { id: GlyphId; /** A colour token. */ hue?: string } = $props();
</script>

<svg viewBox="-8 -8 16 16" aria-hidden="true" style="color: var({hue})">
  <path class="fill" d={GLYPH[id].fill} />
  <path class="line" d={GLYPH[id].line} />
</svg>

<style>
  svg {
    flex: none;
    width: 16px;
    height: 16px;
    overflow: visible;
  }
  .fill {
    fill: currentColor;
    stroke: none;
  }
  .line {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linejoin: round;
  }
</style>
