<script lang="ts">
  // Where an item comes from, as fixed places: each source keeps its spot
  // and is lit or faint, so a column of rows reads downwards.
  import type { CatalogSource } from "$lib/bindings";
  import { SOURCE_LOOK } from "$lib/catalog/look";
  import { SOURCES, sourcesText } from "$lib/catalog/model";

  let { sources }: { sources: CatalogSource[] } = $props();
  const text = $derived(sourcesText(sources));
</script>

<span class="ways" role="img" aria-label={text} data-tip={text}>
  {#each SOURCES as s (s)}
    {@const look = SOURCE_LOOK[s]}
    {@const Icon = look.icon}
    <i class:has={sources.includes(s)} style="--hue: {look.hue}"><Icon size={15} /></i>
  {/each}
</span>

<style>
  .ways {
    display: grid;
    grid-template-columns: repeat(6, 19px);
    gap: 4px;
  }
  i {
    display: grid;
    place-items: center;
    width: 19px;
    height: 19px;
    color: color-mix(in srgb, var(--text) 13%, transparent);
  }
  i.has {
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
  }
</style>
