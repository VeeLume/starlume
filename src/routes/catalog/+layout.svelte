<script lang="ts">
  // The Items page's two views on the Ships page's tab row: every item, and
  // the ships missions spawn with the parts on them. The header, the data
  // and what stands in for it while there is none are theirs together; each
  // tab keeps its own search, and going back to one finds it as it was left.
  import { onMount, type Snippet } from "svelte";
  import { beforeNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import { fmtN } from "$lib/catalog/model";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { itemCatalog, loadItemCatalog, refreshPrices, watchItemCatalog } from "$lib/state/itemCatalog.svelte";

  let { children }: { children: Snippet } = $props();

  const channel = $derived(dataStore.channel);
  let ready = $state(false);

  // The statuses count too: a new build under the same channel is a new list.
  $effect(() => {
    void dataStore.statuses;
    if (channel) void loadItemCatalog(channel);
  });
  onMount(() => {
    const unwatch = watchItemCatalog();
    let gone = false;
    void (async () => {
      await ensureChannel();
      ready = true;
      if (!gone) void refreshPrices();
    })();
    return () => {
      gone = true;
      unwatch();
    };
  });

  /** Each tab's search, as it was left. */
  let left = $state<Record<string, string>>({});
  beforeNavigate(() => {
    left[location.pathname] = location.search;
  });
  const tabs = $derived([
    { path: "/catalog", label: "Items", n: itemCatalog.listed },
    { path: "/catalog/ships", label: "Mission ships", n: itemCatalog.ships?.length ?? null },
  ]);

  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");
</script>

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <header class="tabs">
      <h1>Items</h1>
      <nav aria-label="Items">
        {#each tabs as t (t.path)}
          {@const on = page.url.pathname === t.path}
          <a class="tab" class:active={on} aria-current={on ? "page" : undefined} href={on ? t.path : t.path + (left[t.path] ?? "")}
            >{t.label}{#if t.n != null}<span class="n">{fmtN(t.n)}</span>{/if}</a
          >
        {/each}
      </nav>
      <span class="grow"></span>
      {#if itemCatalog.prices && !itemCatalog.prices.fetchedAt}
        {#if itemCatalog.prices.online}
          <span class="note">{itemCatalog.prices.error ? "Shop prices could not be read" : "Reading shop prices…"}</span>
        {:else}
          <a class="note" href="/settings/online">Shop prices need online mode</a>
        {/if}
      {/if}
      {#if channel}<span class="note build">{channel.toUpperCase()} {release}</span>{/if}
    </header>
    {#if itemCatalog.error}<p class="error">{itemCatalog.error}</p>{/if}
    {@render children()}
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
  .tabs {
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
  .note {
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  a.note {
    color: var(--primary-text);
  }
  .build {
    font-family: var(--font-mono);
    color: var(--text-faint);
  }
</style>
