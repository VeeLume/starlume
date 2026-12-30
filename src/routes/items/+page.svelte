<script lang="ts">
  // What you own, by where it is. The layout shows it once they are read.
  import { createItemsBrowse } from "$lib/components/items/explorer/browse";
  import Explorer from "$lib/components/items/explorer/Explorer.svelte";
  import { itemsStore } from "$lib/state/items.svelte";

  const browse = createItemsBrowse();
</script>

{#if itemsStore.tree}
  <Explorer tree={itemsStore.tree} view="items" {browse} />
{/if}
