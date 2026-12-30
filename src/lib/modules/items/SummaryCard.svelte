<script module lang="ts">
  import Self from "./SummaryCard.svelte";
  export { card };
</script>

<script lang="ts">
  // My Items on Home: what the cached inventory holds and how old it is.
  // The cached read is local and ungated; refreshing stays on the page
  // (the one gated network call).
  import { Card, Figure, Figures } from "@veelume/ui";
  import { onMount } from "svelte";
  import { itemsStore, loadItems } from "$lib/state/items.svelte";

  const summary = $derived(itemsStore.summary);
  const when = $derived(
    summary?.fetched_at
      ? new Date(summary.fetched_at * 1000).toLocaleString([], { dateStyle: "short", timeStyle: "short" })
      : "",
  );

  onMount(() => void loadItems());
</script>

{#snippet card()}<Self />{/snippet}

<Card>
  {#if summary?.fetched_at}
    <div class="figures"><Figures>
      <Figure label="Items" href="/items" value={String(summary.items.toLocaleString())} />
      <Figure label="Storage spots" href="/items" value={String(summary.stashes.toLocaleString())} />
      <Figure label="Entitlements" href="/items" value={String(summary.entitlements.toLocaleString())} />
      {#if summary.loadouts != null}
        <Figure label="Loadouts" href="/items" value={String(summary.loadouts.toLocaleString())} />
      {/if}
    </Figures></div>
    <p class="label">Read from the game {when}</p>
  {:else if summary}
    <p class="dim">
      Not read yet. Turn on “Items &amp; ships” in <a href="/settings/online">Settings → Online</a>,
      then refresh on <a href="/items">My Items</a>.
    </p>
  {/if}
</Card>

<style>
  /* Two of them in a narrow window: four would take a second row, and the card
     would outgrow its place. */
  .figures {
    container-type: inline-size;
  }
  @container (width < 300px) {
    .figures :global(.vk-figures > :nth-child(2)),
    .figures :global(.vk-figures > :nth-child(3)) {
      display: none;
    }
  }
  p {
    margin: 8px 0 0;
  }
</style>
