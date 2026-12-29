<script lang="ts">
  // The "No air" sign: what to do, and the health it costs. Sized in px of a
  // 2560x1440 screen times --s, which the host sets.
  import type { NoAirView } from "$lib/bindings";
  import { TriangleAlert } from "lucide-svelte";
  import { SPOT } from "./noAir";

  let { view, left, top }: { view: NoAirView; left: number; top: number } = $props();
</script>

<section class="sign" role="alert" style:left="{left}px" style:top="{top}px" style:--w={SPOT.w}>
  <i class="icon"><TriangleAlert /></i>
  <span class="words"><b>No air</b><span>Helmet on</span></span>
  <span class="health"><b>{view.health} %</b><span>Health</span></span>
</section>

<style>
  .sign {
    position: absolute;
    box-sizing: border-box;
    width: calc(var(--s) * var(--w) * 1px);
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 14px);
    padding: calc(var(--s) * 12px) calc(var(--s) * 18px);
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    border: calc(var(--s) * 2px) solid var(--destructive);
    border-radius: calc(var(--s) * 10px);
    color: var(--text);
    font-family: var(--font-body);
    font-size: calc(var(--s) * 16px);
    line-height: 1.25;
    pointer-events: none;
  }
  .icon {
    flex: none;
    width: calc(var(--s) * 42px);
    height: calc(var(--s) * 42px);
    color: var(--destructive-text);
  }
  .icon :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .words,
  .health {
    display: flex;
    flex-direction: column;
    white-space: nowrap;
  }
  .words {
    flex: 1;
  }
  .words b {
    font-size: calc(var(--s) * 30px);
    font-weight: 600;
    color: var(--destructive-text);
  }
  .health {
    align-items: flex-end;
  }
  .health b {
    font-family: var(--font-mono);
    font-weight: 500;
    font-size: calc(var(--s) * 26px);
    line-height: calc(var(--s) * 37px);
    color: var(--text-strong);
  }
</style>
