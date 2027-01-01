<script lang="ts">
  // The heading over a group of a catalog's list, with how many it has.
  let { label, count }: { label: string; count: number } = $props();
</script>

<div><b>{label}</b><span>{count.toLocaleString("en-US")}</span></div>

<style>
  div {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 14px 0 6px;
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
