<script lang="ts">
  // The heading over a group of a catalog's list, with how many it has.
  // It can lead to the rest of its group.
  let { label, count, more = undefined }: { label: string; count: number; more?: { label: string; press: () => void } } = $props();
</script>

<div><b>{label}</b><span>{count.toLocaleString("en-US")}</span>{#if more}<button type="button" onclick={more.press}>{more.label}</button>{/if}</div>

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
  button {
    all: unset;
    margin-left: auto;
    font-size: 0.75rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  button:hover {
    text-decoration: underline;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
