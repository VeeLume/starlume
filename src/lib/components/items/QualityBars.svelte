<script lang="ts">
  // How much of a material there is at each quality, from 0 to 1000. Each
  // quality stands alone: two of them are never one amount.
  let { hue, bars }: { hue: string; bars: { quality: number; amount: number; tip: string }[] } = $props();

  const most = $derived(Math.max(...bars.map((b) => b.amount)));
</script>

<div class="plot" style:--ore={hue} role="img" aria-label="Amount at each quality from 0 to 1000">
  <div>
    <i class="half"></i>
    {#each bars as b (b.quality)}
      <i class="bar" class:low={b.quality < 500} style:left="{b.quality / 10}%" style:height="{Math.max(8, (b.amount / most) * 100)}%" data-tip={b.tip}></i>
    {/each}
  </div>
  <p><span>0</span><span>500</span><span>1000</span></p>
</div>

<style>
  .plot {
    margin: 22px 0 4px;
  }
  .plot > div {
    position: relative;
    height: 74px;
    border-bottom: 1px solid color-mix(in oklab, var(--hue) 35%, transparent);
  }
  .half {
    position: absolute;
    inset: 0 auto 0 50%;
    border-left: 1px dashed color-mix(in oklab, var(--foreground) 30%, transparent);
  }
  .bar {
    position: absolute;
    bottom: 0;
    width: 12px;
    margin-left: -6px;
    border-radius: 3px 3px 0 0;
    background: var(--ore);
  }
  .low {
    background: color-mix(in oklab, var(--ore) 42%, var(--background));
  }
  p {
    display: flex;
    justify-content: space-between;
    margin: 3px 0 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
