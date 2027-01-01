<script lang="ts">
  // Every ship. One is opened on its Build page from its pane.
  import { untrack } from "svelte";
  import { goto } from "$app/navigation";
  import ShipsHome from "$lib/modules/ships/ShipsHome.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { loadHome, openOn, openShip, shipsHome, shipsStore } from "$lib/state/ships.svelte";

  const channel = $derived(dataStore.channel);
  // Again whenever it shows: what was opened last moves.
  $effect(() => {
    const c = channel;
    if (c) untrack(() => void loadHome(c));
  });

  function build(guid: string, loadout?: string) {
    if (loadout && channel) void openOn(channel, guid, loadout);
    else openShip(guid);
    void goto("/ships/build");
  }
</script>

{#if channel}<ShipsHome {channel} ships={shipsStore.ships ?? []} home={shipsHome.view} onbuild={build} />{/if}
