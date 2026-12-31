<script lang="ts">
  // The frame of the two Items pages the sidebar lists: every item, and the
  // ships missions spawn with the parts on them. The data and what stands in
  // for it while there is none are theirs together.
  import { onMount, type Snippet } from "svelte";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import { keepSearch } from "$lib/keepSearch";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemCatalog, loadItemCatalog, refreshPrices, watchItemCatalog } from "$lib/state/itemCatalog.svelte";

  let { children }: { children: Snippet } = $props();

  const channel = $derived(dataStore.channel);
  let ready = $state(false);

  // The statuses count too: a new build under the same channel is a new list.
  $effect(() => {
    void dataStore.statuses;
    if (channel) void loadItemCatalog(channel);
  });
  onMount(() => {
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
    };
  });

  keepSearch();

  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** The items' own page says how old the prices are in its left column. */
  const items = $derived(page.url.pathname === "/catalog");
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");
</script>

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page" class:tight={items}>
    <PageBar title={items ? "Items" : "Mission ships"}>
      {#if !items && itemCatalog.prices && !itemCatalog.prices.fetchedAt}
        {#if itemCatalog.prices.online}
          <span class="note">{itemCatalog.prices.error ? "Shop prices could not be read" : "Reading shop prices…"}</span>
        {:else}
          <a class="note" href="/settings/online">Shop prices need online mode</a>
        {/if}
      {/if}
      {#if !items && channel}<span class="note build">{channel.toUpperCase()} {release}</span>{/if}
    </PageBar>
    {#if itemCatalog.error}<p class="error">{itemCatalog.error}</p>{/if}
    {@render children()}
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    --page-gap: var(--space-5);
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
  .tight {
    --page-gap: 12px;
  }
  .note {
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  a.note {
    color: var(--primary-text);
  }
  .build {
    font-family: var(--font-mono);
    color: var(--text-faint);
  }
</style>
