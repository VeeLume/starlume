<script lang="ts">
  // My Items on Home: what the cached inventory holds and how old it is.
  // The cached read is local and ungated; refreshing stays on the page
  // (the one gated network call).
  import { Figure, Figures } from "@veelume/ui";
  import { onMount } from "svelte";
  import { itemsStore, loadItems } from "$lib/state/items.svelte";

  const summary = $derived(itemsStore.summary);
  const updated = $derived(
    summary?.fetched_at
      ? new Date(summary.fetched_at * 1000).toLocaleString([], { dateStyle: "short", timeStyle: "short" })
      : null,
  );

  onMount(() => void loadItems());
</script>

{#if summary?.fetched_at}
  <Figures class="grid-cols-2!">
    <Figure label="Items" value={String(summary.items.toLocaleString())} />
    <Figure label="Storage spots" value={String(summary.stashes.toLocaleString())} />
    <Figure label="Entitlements" value={String(summary.entitlements.toLocaleString())} />
    {#if summary.loadouts != null}
      <Figure label="Loadouts" value={String(summary.loadouts.toLocaleString())} />
    {/if}
  </Figures>
  <p class="dim small">Read from the game {updated}.</p>
{:else if summary}
  <p class="dim">
    Not read yet. Turn on “Items &amp; ships” in <a href="/settings/online">Settings → Online</a>,
    then refresh on <a href="/items">My Items</a>.
  </p>
{/if}

<style>
  p {
    margin: 0 0 4px;
  }
  .small {
    margin: 8px 0 0;
    font-size: var(--text-small);
  }
</style>
