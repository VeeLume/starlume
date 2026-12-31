<script lang="ts">
  // The frame of Mining's pages, which the sidebar lists: the Calculator (one
  // scanned rock against your ship: whether it cracks, how to fly it, what
  // would help), the Rock finder (where rocks spawn and how the ship fares
  // there, from the game's spawn rules), your Loadouts and your Crew's, and
  // the Overlay (the rocks the overlay read over the game, and what it needs).
  // The game data and the solves are theirs together. No network.
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import { page } from "$app/state";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import PageBar from "$lib/components/PageBar.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import {
    listenForMiningChanges,
    loadClassTable,
    loadMassBand,
    loadMiningAreas,
    loadMiningCatalog,
    loadMiningState,
    miningStore,
    solveRock,
  } from "$lib/state/mining.svelte";

  let { children }: { children: Snippet } = $props();

  /** Typing settles before a solve: it runs a few thousand simulated attempts. */
  const SOLVE_DEBOUNCE_MS = 300;

  const TITLES: Record<string, string> = {
    "/mining": "Mining calculator",
    "/mining/rocks": "Rock finder",
    "/mining/loadouts": "Mining loadouts",
    "/mining/crew": "Mining crew",
    "/mining/overlay": "Mining overlay",
  };
  /** The pages whose columns scroll for themselves. */
  const OWN_SCROLL = ["/mining", "/mining/rocks", "/mining/loadouts", "/mining/crew"];
  const path = $derived(page.url.pathname);

  let ready = $state(false);
  const channel = $derived(dataStore.channel);
  const catalog = $derived(miningStore.catalog);
  const loadout = $derived(miningStore.loadout);

  $effect(() => {
    const c = channel;
    if (c)
      untrack(() => {
        void loadMiningCatalog(c);
        void loadMiningAreas(c);
      });
  });

  // Re-solve when the rock, the tried mass, the loadout or the build changes.
  $effect(() => {
    const c = channel;
    const key = JSON.stringify([miningStore.rock, miningStore.massOverride, loadout, catalog !== null]);
    if (!c || !catalog || !key) return;
    const t = setTimeout(() => void solveRock(c), SOLVE_DEBOUNCE_MS);
    return () => clearTimeout(t);
  });

  // The mass band follows the scanned composition and the loadout (not the
  // tried mass: the band is the axis the slider moves along).
  $effect(() => {
    const c = channel;
    const key = JSON.stringify([miningStore.rock, miningStore.source?.heaviest, loadout, catalog !== null]);
    if (!c || !catalog || !key) return;
    const t = setTimeout(() => void loadMassBand(c), SOLVE_DEBOUNCE_MS);
    return () => clearTimeout(t);
  });

  // The finder's lists show how the loadout fares on every rock type.
  $effect(() => {
    const c = channel;
    const key = JSON.stringify(loadout);
    if (!c || !catalog || path !== "/mining/rocks" || !key) return;
    untrack(() => void loadClassTable(c));
  });

  let unlisten: UnlistenFn | undefined;
  onMount(() => {
    void (async () => {
      unlisten = await listenForMiningChanges(() => dataStore.channel);
      await ensureChannel();
      ready = true;
      await loadMiningState();
    })();
  });
  onDestroy(() => unlisten?.());
</script>

<div class="page" class:tight={OWN_SCROLL.includes(path)} class:stacks={path !== "/mining/rocks" && OWN_SCROLL.includes(path)}>
  <PageBar title={TITLES[path] ?? "Mining"} />

  {#if ready && !channel}
    <NoGameData />
  {:else if miningStore.catalogError}
    <p class="error">{miningStore.catalogError}</p>
  {:else if catalog && miningStore.state && channel}
    {@render children()}
  {:else if ready}
    <NoGameData waiting />
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    --page-gap: 16px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
    overflow: auto;
  }
  /* Its columns scroll for themselves, up to the window's edge. */
  .tight {
    --page-gap: 12px;
    overflow: visible;
  }
  /* Where they stand under each other, the whole page scrolls. */
  @media (max-width: 1500px) {
    .stacks {
      height: auto;
      min-height: 100%;
    }
  }
</style>
