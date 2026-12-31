<script lang="ts" module>
  export interface KeyPart {
    label: string;
    /** As the chart fills it. */
    fill: string;
    /** 0 to 1. */
    share: number;
  }
</script>

<script lang="ts">
  // What a chart's colours are and how much each comes to; the ones that come
  // to nothing stay out.
  let { parts }: { parts: KeyPart[] } = $props();

  const p100 = (v: number) => Math.round(v * 100);
</script>

<p>
  {#each parts.filter((k) => p100(k.share)) as k (k.label)}<span><i style:background={k.fill}></i>{k.label}<b>{p100(k.share)}%</b></span>{/each}
</p>

<style>
  p {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    flex: none;
    min-height: 32px;
    margin: 0;
    padding-top: 12px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
</style>
