<script lang="ts">
  // Plan and Bookmark for one item: owning one more of it than you do now,
  // however it is come by.
  import type { CatalogItemView } from "$lib/bindings";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { addItemPlan, plansStore } from "$lib/state/plans.svelte";

  let { item, small = false }: { item: CatalogItemView; small?: boolean } = $props();

  const add = (parked: boolean) => (dataStore.channel ? addItemPlan(dataStore.channel, item.guids, item.name, parked) : Promise.resolve(false));
</script>

<PlanPair plan={plansStore.itemOf(item.guids)} {add} what={item.name} {small} />
