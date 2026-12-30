<script lang="ts">
  // Where each rock spawns. The layout shows it once the data is there.
  import RockFinder from "$lib/modules/mining/RockFinder.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { miningStore } from "$lib/state/mining.svelte";
</script>

{#if miningStore.catalog && dataStore.channel}
  <RockFinder catalog={miningStore.catalog} channel={dataStore.channel} loadout={miningStore.loadout} />
{/if}
