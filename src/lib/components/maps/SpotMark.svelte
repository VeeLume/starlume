<script lang="ts">
  // Where one lands at a place: a hangar is square, a pad round, a docking
  // port a small diamond. The letters are the size.
  import type { SpotKind } from "$lib/bindings";

  let { kind, short = "", key = false }: { kind: SpotKind; short?: string; /** In the key at the foot of the map. */ key?: boolean } = $props();
</script>

<span class="mark {kind}" class:key>{short}</span>

<style>
  .mark {
    display: grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    box-sizing: border-box;
    border: 1px solid color-mix(in srgb, var(--hue) 75%, var(--bg-sunk));
    background: color-mix(in srgb, var(--hue) 26%, var(--bg-sunk));
    font: 600 11px/1 var(--font-mono);
    color: color-mix(in srgb, var(--hue) 40%, var(--text-strong));
  }
  .hangar {
    --hue: var(--hue-apricot);
    border-radius: 4px;
  }
  .pad {
    --hue: var(--hue-teal);
    border-radius: 999px;
  }
  .key {
    min-width: 12px;
    height: 12px;
  }
  .docking {
    --hue: var(--hue-sand);
    min-width: 10px;
    height: 10px;
    border-radius: 2px;
    transform: rotate(45deg);
  }
</style>
