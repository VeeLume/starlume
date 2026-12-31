<script lang="ts">
  // The one warning over the game: a word, how, and the figure it is about,
  // between two lines in its colour. Sizes as in glass.css.
  import { ArrowDown, ArrowUp, TriangleAlert, CircleStop } from "lucide-svelte";
  import type { CallShown } from "./calls";

  let { call }: { call: CallShown } = $props();

  const ICONS = { air: TriangleAlert, pull: ArrowUp, brake: CircleStop, down: ArrowDown };
  const Icon = $derived(ICONS[call.id]);
</script>

<div class="call ov-{call.tone}">
  <i><Icon /></i>
  <span class="words"><b class="ov-glow">{call.word}</b><small>{call.say}</small></span>
  {#if call.figure}
    <span class="figure"><b class="ov-glow">{call.figure}</b><small>{call.unit}</small></span>
  {/if}
</div>

<style>
  .call {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 18px);
    min-width: calc(var(--s) * 420px);
    padding: calc(var(--s) * 14px) calc(var(--s) * 24px);
    border-block: calc(var(--s) * 3px) solid;
  }
  i {
    flex: none;
    width: calc(var(--s) * 46px);
    height: calc(var(--s) * 46px);
  }
  i :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
    filter: drop-shadow(0 0 calc(var(--s) * 6px) currentColor);
  }
  .words {
    flex: 1;
  }
  .words b,
  .figure b {
    display: block;
    font: 700 calc(var(--s) * 46px) / 1 var(--font-display);
  }
  .figure b {
    font-size: calc(var(--s) * 32px);
    line-height: calc(var(--s) * 46px);
  }
  .figure {
    text-align: right;
  }
  .call small {
    display: block;
    min-height: 1.25em;
    margin-top: calc(var(--s) * 5px);
    font-size: calc(var(--s) * 20px);
    color: var(--foreground);
  }
  .figure small {
    margin-top: 0;
    font-size: calc(var(--s) * 18px);
  }
</style>
