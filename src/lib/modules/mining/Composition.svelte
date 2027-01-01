<script lang="ts">
  // What is in a rock: each ore and quality with its share, what is not ore
  // last and quiet.
  import OreCube from "$lib/components/OreCube.svelte";
  import type { Part } from "./ores";

  let { parts }: { parts: Part[] } = $props();

  const share = (v: number) => `${v < 1 ? v.toFixed(1) : Math.round(v)}%`;
</script>

<ul>
  {#each parts as p, i (i)}
    <li class:inert={p.inert}>
      <OreCube hue={p.hue} size={16} />
      <b>{p.name}</b>
      {#if p.quality !== null}<span>Quality {p.quality}</span>{/if}
      <strong>{share(p.percent)}</strong>
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 1rem;
    font-variant-numeric: tabular-nums;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  span {
    color: var(--text-dim);
    white-space: nowrap;
  }
  strong {
    margin-left: auto;
    font-weight: var(--weight-semibold);
  }
  .inert b,
  .inert strong {
    font-weight: 400;
    color: var(--text-dim);
  }
</style>
