<script lang="ts" module>
  export interface KindEntry {
    id: string;
    name: string;
    icon: unknown;
    hue: string;
    n: number;
    /** It has none at all, whatever is picked: then it is left out. */
    never?: boolean;
  }
</script>

<script lang="ts">
  // What My Items' lists can be of, under the place: the kinds in their groups,
  // each with how many of it the place and the search leave.
  import RailEntry from "$lib/components/browse/RailEntry.svelte";

  let { groups, picked, onpick }: { groups: { name: string; kinds: KindEntry[] }[]; picked: string; onpick: (id: string) => void } = $props();

  const shown = $derived(groups.map((g) => ({ ...g, kinds: g.kinds.filter((k) => !k.never || k.id === picked) })).filter((g) => g.kinds.length));
</script>

{#each shown as g (g.name)}
  {#if g.name}<p class="label">{g.name}</p>{/if}
  {#each g.kinds as k (k.id)}
    <RailEntry icon={k.icon} hue={k.hue} name={k.name} n={k.n} on={k.id === picked} onclick={() => onpick(k.id)} />
  {/each}
{/each}

<style>
  .label {
    margin: 0;
    padding: 14px 10px 4px;
  }
</style>
