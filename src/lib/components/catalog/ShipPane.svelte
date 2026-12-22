<script lang="ts">
  // One mission ship opened: the parts it carries, the ones no shop sells
  // first, and the missions that can spawn it. A part opens on the Items tab.
  import { SOURCE_LOOK } from "$lib/catalog/look";
  import { fmtN } from "$lib/catalog/model";
  import { partText, type Ship } from "$lib/catalog/ships";
  import PaneHead from "./PaneHead.svelte";
  import PaneSection from "./PaneSection.svelte";

  let { ship, priced }: { ship: Ship; /** Shop prices were read once. */ priced: boolean } = $props();

  const parts = $derived(
    ship.parts.map((p) => ({
      main: p.name,
      under: partText(p, ship.loadouts),
      href: `/catalog?sel=${encodeURIComponent(p.guid)}`,
      value: !priced ? undefined : p.price == null ? "not sold" : fmtN(p.price),
      unit: priced && p.price != null ? "aUEC" : undefined,
    })),
  );
  const missions = $derived(ship.missions.map((m) => ({ main: m.title, under: m.faction ?? undefined })));
</script>

<article>
  <PaneHead look={SOURCE_LOOK.ship} title={ship.name} sub={ship.role ?? ""} />
  {#key ship.name}
    {#if parts.length}
      <PaneSection title="Parts it carries" caption={priced ? "Lowest shop price" : ""} lines={parts} first={12} />
    {/if}
    <PaneSection title="Missions" caption={fmtN(missions.length)} lines={missions} first={8} />
  {/key}
</article>

<style>
  article {
    display: flex;
    flex-direction: column;
  }
</style>
