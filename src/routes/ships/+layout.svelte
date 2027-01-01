<script lang="ts">
  // The frame of Ships' two pages, which the sidebar lists: every ship, and
  // the open ship's Build page. The list of ships is theirs together. Reads
  // the cooked game data only: no network.
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import { keepSearch } from "$lib/keepSearch";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { listenForShipChanges, loadFleet, loadImages, loadMarket, loadParts, loadPlaces, loadShips, refreshImages, shipsStore } from "$lib/state/ships.svelte";

  let { children }: { children: Snippet } = $props();
  keepSearch();

  let ready = $state(false);
  const channel = $derived(dataStore.channel);

  $effect(() => {
    const c = channel;
    if (c)
      untrack(() => {
        void loadShips(c).then(() => {
          void loadImages(c);
          void loadMarket(c);
        });
        void loadFleet(c);
        void loadParts(c);
        void loadPlaces(c);
        refreshImages();
      });
  });

  let unlisten: UnlistenFn | undefined;
  onMount(() => {
    void (async () => {
      unlisten = await listenForShipChanges(() => dataStore.channel);
      await ensureChannel();
      ready = true;
    })();
  });
  onDestroy(() => unlisten?.());
</script>

<div class="page">
  {#if ready && !channel}
    <NoGameData />
  {:else if shipsStore.shipsError}
    <p class="error">{shipsStore.shipsError}</p>
  {:else if shipsStore.ships && channel}
    {@render children()}
  {:else if ready}
    <NoGameData waiting />
  {/if}
</div>

<style>
  .page {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    --page-gap: 16px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
</style>
