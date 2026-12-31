<script lang="ts" module>
  export interface Fact {
    label: string;
    value: string;
    /** What it means, where the word alone does not say it. */
    tip?: string;
    tone?: "good" | "warn" | "bad";
  }
</script>

<script lang="ts">
  // A few figures in one box, each under its word. A word with a dotted line
  // explains itself when pointed at.
  let { facts, cols = facts.length }: { facts: Fact[]; cols?: number } = $props();
</script>

<dl style:--n={cols}>
  {#each facts as f (f.label)}
    <div>
      <dt>{#if f.tip}<span class="tip" data-tip={f.tip}>{f.label}</span>{:else}{f.label}{/if}</dt>
      <dd class={f.tone}>{f.value}</dd>
    </div>
  {/each}
</dl>

<style>
  dl {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    gap: 1px;
    flex: none;
    margin: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--border);
    font-variant-numeric: tabular-nums;
  }
  dl > div {
    min-width: 0;
    padding: 8px 12px;
    background: var(--facts-bg, var(--bg));
  }
  dt {
    font-size: 0.75rem;
    line-height: 1.4;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .tip {
    border-bottom: 1px dotted color-mix(in srgb, var(--text-dim) 55%, transparent);
    cursor: help;
  }
  dd {
    margin: 0;
    font-size: 1.125rem;
    font-weight: var(--weight-semibold);
    line-height: 1.4;
    color: var(--text-strong);
    white-space: nowrap;
  }
  .good {
    color: var(--success-text);
  }
  .warn {
    color: var(--warning-text);
  }
  .bad {
    color: var(--destructive-text);
  }
</style>
