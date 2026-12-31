<script lang="ts">
  // Thirst and hunger as chips that fit below the game's status cards: one
  // figure each, and a bar with what just came on top. Sizes as in glass.css.
  import type { OverlayNeedsView } from "$lib/bindings";
  import { Droplet, Utensils } from "lucide-svelte";
  import { needsOf } from "./needs";

  let { view }: { view: OverlayNeedsView } = $props();
</script>

<div class="chips">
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
    display: flex;
    gap: calc(var(--s) * 11px);
  }
  /* As wide as one of the game's cards, whatever it says: nothing shifts. */
  .chip {
    width: calc(var(--s) * 104px);
    padding: calc(var(--s) * 4px) calc(var(--s) * 9px) calc(var(--s) * 7px);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font: 700 calc(var(--s) * 18px) / calc(var(--s) * 25px) var(--font-display);
  }
  .icon {
    width: calc(var(--s) * 18px);
    height: calc(var(--s) * 18px);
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
    height: calc(var(--s) * 4px);
    border-radius: calc(var(--s) * 2px);
    overflow: hidden;
    background: color-mix(in srgb, var(--foreground) 26%, transparent);
  }
  .was {
    background: color-mix(in srgb, var(--foreground) 70%, transparent);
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
