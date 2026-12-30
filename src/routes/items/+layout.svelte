<script lang="ts">
  // The frame of My Items' pages, which the sidebar lists: the explorer over
  // the player's items, ships and resources. The data is the cached inventory
  // (svc-dossier) joined with the game data (mod-items); "Refresh" is the one
  // network call, gated.
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import { Button } from "@veelume/ui";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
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
  const updated = $derived(
    fetched ? new Date(fetched * 1000).toLocaleString([], { dateStyle: "short", timeStyle: "short" }) : null,
  );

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
  <SubPageHead title={TITLES[page.url.pathname] ?? "My Items"}>
    <span class="updated">{updated ? `Read from the game ${updated}` : "Not read yet"}</span>
    <Button variant="secondary" onclick={refreshItems} disabled={itemsStore.refreshing}>{itemsStore.refreshing ? "Reading…" : "Refresh"}</Button>
  </SubPageHead>

  {#if itemsStore.error}<p class="text-sm text-destructive">{itemsStore.error}</p>{/if}
  {#if itemsStore.finderError}<p class="text-sm text-destructive">{itemsStore.finderError}</p>{/if}
  {#if itemsStore.summary && itemsStore.summary.failed.length > 0}
    <p class="text-sm muted">
      {itemsStore.summary.failed.length} storage location(s) couldn't be read this time; their items are missing below.
    </p>
  {/if}

  {#if ready && !dataStore.channel}
    <NoGameData />
  {:else if !fetched}
    <p class="muted">
      Press “Refresh” to read your items and ships. It needs “Items &amp; ships” on in
      <a href="/settings/online">Settings → Online</a>.
    </p>
  {:else if tree}
    {@render children()}
  {:else if itemsStore.loading}
    <p class="muted">Loading…</p>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
    min-height: 0;
  }
  .updated {
    white-space: nowrap;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
</style>
