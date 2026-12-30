<script lang="ts">
  // Your crew's loadouts, and who flies what. The layout shows it once the data is there.
  import Crew from "$lib/modules/mining/Crew.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { miningStore } from "$lib/state/mining.svelte";
</script>

{#if miningStore.catalog && dataStore.channel}
  <Crew catalog={miningStore.catalog} channel={dataStore.channel} loadout={miningStore.loadout} />
{/if}
