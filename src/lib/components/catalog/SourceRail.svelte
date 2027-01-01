<script lang="ts" generics="T extends string">
  // The left column of Items and Mission ships: what to browse by over the
  // list of it, and in the foot how old the shop prices are. Those are read
  // again by themselves once UEX has new ones.
  import type { Snippet } from "svelte";
  import BrowseRail from "$lib/components/browse/BrowseRail.svelte";
  import Choice from "$lib/components/Choice.svelte";
  import { itemCatalog } from "$lib/state/itemCatalog.svelte";
  import { ago } from "$lib/text";

  let { label, tabs, tab = $bindable(), children }: { label: string; tabs: { value: T; label: string }[]; tab: T; children: Snippet } = $props();

  const prices = $derived(itemCatalog.prices);
  const note = $derived(
    prices?.fetchedAt
      ? `Prices read ${ago(prices.fetchedAt, Date.now())}`
      : !prices
        ? ""
        : !prices.online
          ? "Prices are not read"
          : prices.error
            ? "Prices could not be read"
            : "Reading prices…",
  );
</script>

{#snippet top()}
  <div class="modes"><Choice label="Browse by" options={tabs} value={tab} onchange={(t) => (tab = t as T)} /></div>
{/snippet}

<BrowseRail {label} {top} {note} read busy={false} onread={prices && !prices.online ? undefined : null}>{@render children()}</BrowseRail>

<style>
  .modes {
    margin-bottom: 8px;
  }
</style>
