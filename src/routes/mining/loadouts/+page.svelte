<script lang="ts">
  // Your mining loadouts, measured. The layout shows it once the data is there.
  import Loadouts from "$lib/modules/mining/Loadouts.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { miningStore } from "$lib/state/mining.svelte";
</script>

{#if miningStore.catalog && dataStore.channel}
  <Loadouts catalog={miningStore.catalog} channel={dataStore.channel} loadout={miningStore.loadout} />
{/if}
