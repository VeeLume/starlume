<script lang="ts">
  // The mining layer over the game (decision 01a20c94; the Mining board's
  // Overlay pass): one card, one instruction. The rock as read with
  // Starlume's difficulty word, the lead's instruction for the window large,
  // why it can't be done when it can't, and the charge bar in steps
  // beneath, as on the Calculator's How to crack card. The game's own SCAN
  // RESULTS panel stays visible beside it.
  import type { OverlayMiningView } from "$lib/bindings";
  import ChargeBar from "./ChargeBar.svelte";
  import { TONE_HUE, crackTitle, difficulty, int, oreName, steps as stepsOf } from "./format";

  let { view }: { view: OverlayMiningView } = $props();

  const yours = $derived(view.report?.yours ?? null);
  const guide = $derived(yours?.guide ?? null);
  const steps = $derived(guide ? stepsOf(guide) : []);
  const title = $derived(guide ? crackTitle(guide, steps) : null);
  const word = $derived(yours ? difficulty(yours.eval, yours.guide) : null);
  const rock = $derived(view.reading.rockName ? oreName(view.reading.rockName) : "Rock");
  const short = $derived(yours ? Math.max(0, yours.eval.need - yours.eval.power) : 0);
  const why = $derived.by(() => {
    if (!guide) return view.error;
    if (guide.tooMuchPower) return "Too much power: the charge climbs even at the minimum";
    if (guide.balance === null) return `${int(short)} power short`;
    if (guide.unholdable) return "The waves throw the charge out of the window";
    return null;
  });
</script>

<article class="ov-card">
  <header class="ov-head">
    <span class="ov-rock">{rock}</span>
    {#if view.reading.mass !== null}<span class="ov-mass">{int(view.reading.mass)} t</span>{/if}
    {#if word}<span class="ov-word" style:color={TONE_HUE[word.tone]}>{word.word}</span>{/if}
  </header>
  {#if title}<p class="ov-title" class:warn={guide?.unholdable}>{title}</p>{/if}
  {#if why}<p class="ov-why">{why}</p>{/if}
  {#if steps.length}<ChargeBar {steps} height={260} />{/if}
</article>

<style>
  .ov-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 340px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
  }
  .ov-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .ov-rock {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--text);
  }
  .ov-mass {
    font-family: var(--font-mono);
    font-size: 0.85rem;
    color: var(--text-dim);
  }
  .ov-word {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 0.85rem;
  }
  .ov-title {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.6rem;
    font-weight: 700;
    color: var(--text-strong);
  }
  .ov-title.warn {
    color: var(--warn);
  }
  .ov-why {
    margin: 0;
    font-size: 0.85rem;
    color: var(--text-dim);
  }
</style>
