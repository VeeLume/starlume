<script lang="ts">
  // One of a few, side by side, without a ground of its own: only the picked
  // one is filled. For a switch that stands on the page itself, where the kit's
  // Segmented would be the darkest thing in sight.
  let {
    label,
    options,
    value,
    small = false,
    onchange,
  }: {
    label: string;
    options: { value: string; label: string }[];
    value: string;
    small?: boolean;
    onchange: (value: string) => void;
  } = $props();
</script>

<span class="choice" class:small role="group" aria-label={label}>
  {#each options as o (o.value)}
    <button type="button" class:on={o.value === value} aria-pressed={o.value === value} onclick={() => onchange(o.value)}>{o.label}</button>
  {/each}
</span>

<style>
  .choice {
    display: inline-flex;
    flex: none;
    gap: 2px;
  }
  button {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    height: 32px;
    padding: 0 12px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 500;
    color: var(--text-dim);
    white-space: nowrap;
    cursor: pointer;
  }
  .small button {
    height: 26px;
    padding: 0 9px;
    font-size: 0.75rem;
  }
  button:hover {
    color: var(--text);
  }
  button.on {
    background: var(--accent);
    color: var(--text-strong);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
</style>
