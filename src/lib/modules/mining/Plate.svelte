<script lang="ts">
  // One plate of the mining layer: the frame, at its spot (CSS px in the
  // host), sized in px of a 2560x1440 screen times --s. RockPlate and
  // LivePlate fill it.
  import type { Snippet } from "svelte";

  let {
    left,
    top,
    width,
    kind,
    dim = false,
    children,
  }: { left: number; top: number; width: number; kind: "rock" | "live"; dim?: boolean; children: Snippet } = $props();
</script>

<section class="plate {kind}" class:dim style:left="{left}px" style:top="{top}px" style:width="{width}px">
  {@render children()}
</section>

<style>
  .plate {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    border-radius: calc(var(--s) * 9px);
    color: var(--text);
    font-family: var(--font-body);
    pointer-events: none;
  }
  .rock {
    padding: calc(var(--s) * 14px) calc(var(--s) * 16px);
    gap: calc(var(--s) * 12px);
  }
  .live {
    padding: calc(var(--s) * 10px) calc(var(--s) * 12px);
    gap: calc(var(--s) * 6px);
  }
  .dim {
    opacity: 0.55;
  }
</style>
