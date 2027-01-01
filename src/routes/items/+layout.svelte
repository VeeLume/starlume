<script lang="ts">
  // The frame of My Items' pages, which the sidebar lists: what you own, your
  // ships and your resources. The data is the cached inventory (svc-dossier)
  // joined with the game data (mod-items); reading it again is the one network
  // call, gated, and stands in the foot of each page's left column.
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Button } from "@veelume/ui";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import { loadWhere, whereStore } from "$lib/components/items/where.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import { keepSearch } from "$lib/keepSearch";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemsStore, listenForItemsChanges, loadFinder, loadItems, refreshItems } from "$lib/state/items.svelte";

  let { children }: { children: Snippet } = $props();
  keepSearch();

  const TITLES: Record<string, string> = { "/items/ships": "My ships", "/items/resources": "My resources" };

  let ready = $state(false);
  // The game data's channel, live: during a (re-)cook there is none yet, so
  // the finder loads when it appears (and on every later change), not once
  // at mount.
  const channel = $derived(dataStore.channel);

  const tree = $derived(itemsStore.tree);
  const fetched = $derived(itemsStore.summary?.fetched_at ?? null);
  $effect(() => {
    const c = channel;
    if (c && fetched) untrack(() => void loadFinder(c));
  });
  $effect(() => {
    const c = channel;
    if (c && tree) untrack(() => void loadWhere(c));
  });

  let unlisten: UnlistenFn | undefined;
  onMount(() => {
    void (async () => {
      unlisten = await listenForItemsChanges(() => dataStore.channel);
      await ensureChannel();
      ready = true;
      await loadItems();
    })();
  });
  onDestroy(() => unlisten?.());
</script>

<div class="page">
  <PageBar title={TITLES[page.url.pathname] ?? "My Items"} />

  {#if itemsStore.finderError}<p class="error">{itemsStore.finderError}</p>{/if}

  {#if ready && !dataStore.channel}
    <NoGameData />
  {:else if tree && whereStore.places && fetched}
    {@render children()}
  {:else if ready && itemsStore.summary && !fetched}
    <div class="first">
      <p>Your items and ships are not read yet. Reading them needs “Items &amp; ships” on in <a href="/settings/online">Settings → Online</a>.</p>
      <Button onclick={refreshItems} disabled={itemsStore.refreshing}>{itemsStore.refreshing ? "Reading…" : "Read them"}</Button>
      {#if itemsStore.error}<p class="error">{itemsStore.error}</p>{/if}
    </div>
  {:else if itemsStore.loading}
    <p class="muted">Loading…</p>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    --page-gap: 12px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
  .first {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
  }
  p {
    margin: 0;
  }
  .error {
    font-size: 0.875rem;
    color: var(--destructive-text);
  }
</style>
