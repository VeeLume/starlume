<script lang="ts">
  // The pieces of an armour set in its pane: one of them is shown. A tick is on
  // the ones that are yours.
  import { Check } from "lucide-svelte";

  let {
    pieces,
    picked,
    marked,
    mark,
    onpick,
  }: {
    pieces: string[];
    picked: string;
    marked: string[];
    /** What the tick says. */
    mark: string;
    onpick: (piece: string) => void;
  } = $props();
</script>

<div class="pieces" role="group" aria-label="Piece">
  {#each pieces as p (p)}
    <button type="button" class:on={p === picked} aria-pressed={p === picked} onclick={() => onpick(p)}>
      {p}{#if marked.includes(p)}<span role="img" aria-label={mark}><Check size={13} /></span>{/if}
    </button>
  {/each}
</div>

<style>
  .pieces {
    display: flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }
  button {
    all: unset;
    flex: 1 1 auto;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    height: 30px;
    padding: 0 6px;
    border-radius: var(--radius);
    font-weight: 500;
    color: var(--text-dim);
    white-space: nowrap;
    cursor: pointer;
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
  span {
    display: grid;
    color: var(--success-text);
  }
</style>
