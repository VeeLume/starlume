<script lang="ts">
  // The frame of the two Items pages the sidebar lists: every item, and the
  // ships missions spawn with the parts on them. The data and what stands in
  // for it while there is none are theirs together.
  import { onMount, type Snippet } from "svelte";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import { keepSearch } from "$lib/keepSearch";
  import { loadMarks } from "$lib/state/crafting.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemCatalog, loadItemCatalog, refreshPrices, watchItemCatalog } from "$lib/state/itemCatalog.svelte";
  import { itemsStore, listenForItemsChanges, loadFinder } from "$lib/state/items.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  let { children }: { children: Snippet } = $props();

  const channel = $derived(dataStore.channel);
  let ready = $state(false);

  // The statuses count too: a new build under the same channel is a new list.
  $effect(() => {
    void dataStore.statuses;
    if (channel) void loadItemCatalog(channel);
  });
  // What you hold and can craft is laid over both pages.
  const myItems = $derived(settingsStore.current?.enabled_modules.includes("items") ?? false);
  $effect(() => {
    if (channel && myItems && !itemsStore.finder) void loadFinder(channel);
  });
  onMount(() => {
    void loadMarks();
    const listening = listenForItemsChanges(() => (myItems ? dataStore.channel : null));
    const unwatch = watchItemCatalog();
    let gone = false;
    void (async () => {
      await ensureChannel();
      ready = true;
      if (!gone) void refreshPrices();
    })();
    return () => {
      gone = true;
      unwatch();
      void listening.then((stop) => stop());
    };
  });

  keepSearch();
</script>

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <PageBar title={page.url.pathname === "/catalog" ? "Items" : "Mission ships"} />
    {#if itemCatalog.error}<p class="error">{itemCatalog.error}</p>{/if}
    {@render children()}
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    --page-gap: 12px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
</style>
