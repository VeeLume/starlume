<script lang="ts">
  // Thirst and hunger as chips that fit below the game's status cards: one
  // figure each, and a bar with what just came on top. Sized in px of a
  // 2560x1440 screen times --s, which the host sets.
  import type { OverlayNeedsView } from "$lib/bindings";
  import { Droplet, Utensils } from "lucide-svelte";
  import { needsOf } from "./needs";

  let { view, left, top }: { view: OverlayNeedsView; left: number; top: number } = $props();
</script>

<div class="chips" style:left="{left}px" style:top="{top}px">
  {#each needsOf(view) as n (n.id)}
    {@const Icon = n.id === "thirst" ? Droplet : Utensils}
    <div class="chip t-{n.tone}" aria-label={n.label}>
      <div class="row"><i class="icon"><Icon /></i><b>{n.figure}</b></div>
      <div class="bar"><i class="was" style:width="{n.was}%"></i><i class="came" style:width="{n.came}%"></i></div>
    </div>
  {/each}
</div>

<style>
  .chips {
    position: absolute;
    display: flex;
    gap: calc(var(--s) * 11px);
    pointer-events: none;
  }
  /* As wide as one of the game's cards, whatever it says: nothing shifts. */
  .chip {
    box-sizing: border-box;
    width: calc(var(--s) * 104px);
    padding: calc(var(--s) * 3px) calc(var(--s) * 9px) calc(var(--s) * 6px);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border-radius: calc(var(--s) * 6px);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 16px);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    line-height: calc(var(--s) * 25px);
    white-space: nowrap;
  }
  .row b {
    font-weight: 500;
  }
  .icon {
    width: calc(var(--s) * 16px);
    height: calc(var(--s) * 16px);
  }
  .icon :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .t-low .row {
    color: var(--warning-text);
  }
  .t-red .row {
    color: var(--destructive-text);
  }
  .bar {
    display: flex;
    height: calc(var(--s) * 3px);
    border-radius: calc(var(--s) * 2px);
    overflow: hidden;
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }
  .was {
    background: color-mix(in srgb, var(--text) 60%, transparent);
  }
  .t-low .was {
    background: var(--warning);
  }
  .t-red .was {
    background: var(--destructive);
  }
  .came {
    background: var(--primary);
  }
</style>
