<script lang="ts">
  // Every ship. One picked here opens on its Build page.
  import { untrack } from "svelte";
  import { goto } from "$app/navigation";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
  import ShipsHome from "$lib/modules/ships/ShipsHome.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { loadHome, openShip, shipsHome, shipsStore } from "$lib/state/ships.svelte";

  // Again whenever it shows: what was opened last moves.
  $effect(() => {
    const c = dataStore.channel;
    if (c) untrack(() => void loadHome(c));
  });

  function open(guid: string) {
    openShip(guid);
    void goto("/ships/build");
  }
</script>

<SubPageHead title="Ships" />
<ShipsHome ships={shipsStore.ships ?? []} home={shipsHome.view} onopen={open} />
