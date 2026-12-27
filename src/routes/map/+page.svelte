<script lang="ts">
  // Map (UX board "Map", 2026-12-22): the star map from a system down to the
  // ground of a moon, and the floor plans of the places that have them. Both
  // are made from the player's own game files. Which one shows is in the
  // address, and so is where one is on it.
  import { onMount, untrack } from "svelte";
  import { Loading } from "@veelume/ui";
  import type { MapSiteView } from "$lib/bindings";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import FloorView from "$lib/components/maps/FloorView.svelte";
  import StarView from "$lib/components/maps/StarView.svelte";
  import { shortName, upOf, type Node } from "$lib/maps/star/atlas";
  import { intoOf } from "$lib/maps/star/nav";
  import { createMapUrl } from "$lib/maps/url";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { leaveMap, loadAtlas, loadMapSites, mapStore } from "$lib/state/maps.svelte";

  const url = createMapUrl();
  const v = $derived(url.values);

  let ready = $state(false);
  onMount(() => leaveMap);
  onMount(async () => {
    await Promise.all([ensureChannel(), loadMapSites()]);
    ready = true;
  });

  const channel = $derived(dataStore.channel);
  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");

  // The statuses count too: a new build under the same channel is a new map.
  $effect(() => {
    void dataStore.statuses;
    const c = channel;
    if (c) untrack(() => void loadAtlas(c));
  });
  const refresh = () => channel && void loadAtlas(channel);

  const atlas = $derived(mapStore.atlas);
  const systems = $derived([...(atlas?.systems.values() ?? [])]);
  const site = $derived(mapStore.sites.find((s) => s.id === v.at) ?? null);
  const system = $derived(
    site?.system ?? atlas?.nodes.get(v.place || v.group.split(",")[0])?.system ?? (atlas?.systems.has(v.in) ? v.in : (mapStore.here?.system ?? systems[0]?.name ?? "")),
  );

  const nowhere = { q: "", place: "", deep: "", list: "", group: "", for: "", kind: "", out: "", at: "", floor: "", type: "", sel: "" };
  const goSystem = (name: string) => url.setMany({ ...nowhere, in: name });
  /** Many places can look alike inside: the one it was opened from stays in
   *  the address, to go back to. */
  const openSite = (s: MapSiteView) => {
    const place = atlas?.nodes.get(v.place)?.maps.includes(s.id) ? v.place : "";
    url.setMany({ ...nowhere, in: s.system, at: s.id, place });
  };
  /** From a floor plan back to its place: around it, else on the star map. */
  const from = $derived.by(() => {
    if (!site) return null;
    const has = (n: Node | undefined) => !!n?.maps.includes(site.id);
    const node = [atlas?.nodes.get(v.place), ...(atlas?.nodes.values() ?? [])].find(has);
    const { system, id } = site;
    const outside = !!node && intoOf(node) === "outside";
    return {
      name: (node && atlas && (outside ? shortName(node) : upOf(atlas, node)?.name)) || system,
      go: () => id && url.setMany({ ...nowhere, in: system, place: node?.id ?? "", ...(outside ? { out: "1", sel: id } : {}) }),
    };
  });
</script>

<svelte:window onfocus={refresh} />

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <header class="tabs">
      <h1>Map</h1>
      <nav aria-label="Star system">
        {#each systems as s (s.name)}
          <button type="button" class="tab" class:active={s.name === system} aria-pressed={s.name === system} onclick={() => goSystem(s.name)}
            >{s.name} <span class="n">{s.nodes.size}</span></button
          >
        {/each}
      </nav>
      <span class="grow"></span>
      {#if channel}<span class="build">{channel.toUpperCase()} {release}</span>{/if}
    </header>

    {#if channel && site && from}
      <FloorView {url} {channel} {site} {from} onopen={openSite} />
    {:else if channel && atlas && ready}
      <StarView {url} {channel} {atlas} {system} onopen={openSite} />
    {:else}
      <div class="line"></div>
      {#if v.at}<div class="chips"></div>{/if}
      <div class="frame">
        <div class="empty">
          {#if mapStore.atlasError}
            <p class="error">{mapStore.atlasError}</p>
            <button type="button" class="btn" onclick={refresh}>Try again</button>
          {:else}
            <Loading label="Reading the star map" />
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    height: 100%;
    min-height: 0;
  }
  header.tabs {
    align-items: baseline;
    gap: 12px;
    margin-bottom: 0;
  }
  h1 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.6rem;
    font-weight: var(--weight-bold);
    color: var(--text-strong);
  }
  nav {
    display: flex;
    gap: 2px;
  }
  .grow {
    flex: 1;
  }
  .build {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-faint);
  }

  /* Both views have a search line and the map below it; a floor plan has a
     row of chips between them. */
  .page > :global(.line) {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 40px;
  }
  .page :global(.line .input) {
    flex: none;
    width: 280px;
  }
  .page > :global(.chips) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: 30px;
  }
  .page > :global(.frame) {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-sunk);
  }
  .page :global(.frame > .empty) {
    display: grid;
    place-content: center;
    justify-items: center;
    height: 100%;
    margin-right: 344px;
    color: var(--text-dim);
  }
</style>
