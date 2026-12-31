<script lang="ts">
  // A mission's title: where the game puts a name when it gives the mission,
  // the word for what goes there, quieter than the rest.
  import { textParts } from "./model";

  let { text }: { text: string } = $props();
</script>

<!-- prettier-ignore -->
{#each textParts(text) as p, i (i)}{#if p.slot}<em>{p.text}</em>{:else}{p.text}{/if}{/each}

<style>
  em {
    font-style: normal;
    font-weight: var(--slot-weight, 500);
    color: var(--text-dim);
  }
</style>
