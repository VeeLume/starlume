<script lang="ts">
  // Thirst and hunger in one line that fits below the game's status cards:
  // the level, what a meal just did, and how long it lasts. Sized in px of a
  // 2560x1440 screen times --s, which the host sets.
  import type { OverlayNeedsView } from "$lib/bindings";
  import Pause from "lucide-svelte/icons/pause";
  import { needsOf } from "./needs";

  let { view, left, top }: { view: OverlayNeedsView; left: number; top: number } = $props();
</script>

<section class="strip" style:left="{left}px" style:top="{top}px">
  {#each needsOf(view) as n (n.id)}
    <div class="need t-{n.tone}">
      <div class="row">
        <span>{n.label}</span>
        <b class="level">{n.level}</b>
        <b class="gain">{n.gain ?? ""}</b>
        <span class="until">{n.until}</span>
        <b class="lasts">{n.lasts}</b>
        <i class="holds">{#if n.holds}<Pause fill="currentColor" aria-label="Not falling now" />{/if}</i>
      </div>
      <div class="bar"><i class="was" style:width="{n.was}%"></i><i class="came" style:width="{n.came}%"></i></div>
    </div>
  {/each}
</section>

<style>
  .strip {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    gap: calc(var(--s) * 22px);
    padding: calc(var(--s) * 5px) calc(var(--s) * 12px) calc(var(--s) * 8px);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    border-radius: calc(var(--s) * 7px);
    color: var(--text);
    font-family: var(--font-body);
    font-size: calc(var(--s) * 13px);
    pointer-events: none;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: calc(var(--s) * 7px);
    line-height: calc(var(--s) * 26px);
    white-space: nowrap;
  }
  .row span {
    color: var(--text-dim);
  }
  /* Each figure has its place: nothing shifts while they change. */
  .row b {
    font-family: var(--font-mono);
    font-weight: 500;
    font-size: calc(var(--s) * 17px);
  }
  .level {
    min-width: 5ch;
    text-align: right;
  }
  .gain {
    min-width: 3ch;
    color: var(--accent);
  }
  .until {
    min-width: calc(var(--s) * 52px);
    text-align: right;
  }
  .lasts {
    min-width: 6ch;
    text-align: right;
  }
  .holds {
    align-self: center;
    width: calc(var(--s) * 13px);
    height: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .holds :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .t-low .level,
  .t-low .lasts {
    color: var(--warn);
  }
  .t-red .level,
  .t-red .lasts {
    color: var(--bad);
  }
  .bar {
    display: flex;
    height: calc(var(--s) * 4px);
    border-radius: calc(var(--s) * 2px);
    overflow: hidden;
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }
  .was {
    background: color-mix(in srgb, var(--text) 60%, transparent);
  }
  .t-low .was {
    background: var(--warn);
  }
  .t-red .was {
    background: var(--bad);
  }
  .came {
    background: var(--accent);
  }
</style>
