<script lang="ts">
  // Will this rock crack, and how. The layout shows it once the data is there.
  import Calculator from "$lib/modules/mining/Calculator.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { miningStore } from "$lib/state/mining.svelte";
</script>

{#if miningStore.catalog && dataStore.channel}
  <Calculator catalog={miningStore.catalog} channel={dataStore.channel} loadout={miningStore.loadout} />
{/if}
