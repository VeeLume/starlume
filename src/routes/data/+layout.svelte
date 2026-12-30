<script lang="ts">
  // The frame of the catalog pages the sidebar lists (items, resources,
  // manufacturers), with the browse-channel picker. Missions
  // moved to Contracts, Catalog.
  // These catalogs are app-framework reference surfaces over svc-data, not
  // a module (see CONTRIBUTING module rules). Install and cache management lives
  // in Settings → Game data.
  import { page } from "$app/state";
  import { Select } from "@veelume/ui";
  import PageBar from "$lib/components/PageBar.svelte";
  import { dataStore, setChannel } from "$lib/state/data.svelte";

  let { children } = $props();

  const TITLES: Record<string, string> = { items: "Items", resources: "Resources", manufacturers: "Manufacturers" };
  const title = $derived(TITLES[page.url.pathname.split("/")[2]] ?? "Catalogs");
</script>

<!-- Which install the catalogs show, when there is a choice (Live and PTU both
     cooked). -->
{#snippet channel()}
  <span class="channel">
    {#if dataStore.channel}
      <Select
        label="Channel"
        options={dataStore.browsable.map((c) => ({ value: c, label: c }))}
        value={dataStore.channel}
        onchange={(c) => setChannel(c)}
      />
    {/if}
  </span>
{/snippet}

<PageBar {title} children={dataStore.browsable.length > 1 ? channel : undefined} />

{@render children()}

<style>
  .channel {
    font-size: 0.78rem;
  }
</style>
