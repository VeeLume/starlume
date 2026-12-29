<script lang="ts">
  // The frame of the catalog pages the sidebar lists (items, resources,
  // manufacturers), with the browse-channel picker. Missions
  // moved to Contracts, Catalog.
  // These catalogs are app-framework reference surfaces over svc-data, not
  // a module (see CONTRIBUTING module rules). Install and cache management lives
  // in Settings → Game data.
  import { page } from "$app/state";
  import { Select } from "@veelume/ui";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
  import { dataStore, setChannel } from "$lib/state/data.svelte";

  let { children } = $props();

  const TITLES: Record<string, string> = { items: "Items", resources: "Resources", manufacturers: "Manufacturers" };
  const title = $derived(TITLES[page.url.pathname.split("/")[2]] ?? "Catalogs");
</script>

<div class="head">
<SubPageHead {title}>
  <!-- Which install the catalogs show: a picker only when there is a
       choice (Live + PTU both cooked), a quiet label otherwise. -->
  {#if dataStore.browsable.length > 1 && dataStore.channel}
    <span class="channel">
      <Select
        label="Channel"
        options={dataStore.browsable.map((c) => ({ value: c, label: c }))}
        value={dataStore.channel}
        onchange={(c) => setChannel(c)}
      />
    </span>
  {:else if dataStore.channel}
    <span class="channel dim">{dataStore.channel}</span>
  {/if}
</SubPageHead>
</div>

{@render children()}

<style>
  .head {
    margin-bottom: var(--space-4);
  }
  .channel {
    align-self: center;
    font-size: 0.78rem;
  }
</style>
