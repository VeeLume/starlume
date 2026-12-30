<script lang="ts">
  // What the overlay read over the game, and what it needs. The layout shows it once the data is there.
  import OverlayTab from "$lib/modules/mining/OverlayTab.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { miningStore } from "$lib/state/mining.svelte";
</script>

{#if miningStore.catalog && dataStore.channel}
  <OverlayTab catalog={miningStore.catalog} loadout={miningStore.loadout} />
{/if}
