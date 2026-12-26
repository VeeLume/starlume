<script lang="ts">
  // What a loot container looks like. The frame keeps its size while the
  // picture is drawn, so nothing moves when it comes. A corpse gets an icon:
  // the game would show it as it lies.
  import { Box, PersonStanding } from "lucide-svelte";
  import type { CatalogBoxView } from "$lib/bindings";
  import { askBoxPicture, boxPicture } from "$lib/state/boxPictures.svelte";
  import { dataStore } from "$lib/state/data.svelte";

  let { box }: { box: CatalogBoxView } = $props();

  const channel = $derived(dataStore.channel);
  const url = $derived(channel && box.picture != null ? boxPicture(channel, box.picture) : "");
  $effect(() => {
    if (channel && box.picture != null) askBoxPicture(channel, box.picture);
  });
</script>

<span class="frame">
  {#if url}
    <img src={url} alt="" />
  {:else if url === ""}
    {#if box.body}<PersonStanding size={22} strokeWidth={1.5} />{:else}<Box size={22} strokeWidth={1.5} />{/if}
  {/if}
</span>

<style>
  .frame {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    min-height: 0;
    color: var(--text-dim);
  }
  img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    animation: come 0.16s ease-out;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    img {
      animation: none;
    }
  }
</style>
