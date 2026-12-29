<script lang="ts">
  // The frame of the two Items pages the sidebar lists: every item, and the
  // ships missions spawn with the parts on them. The data and what stands in
  // for it while there is none are theirs together; each keeps its own search,
  // and going from one to the other finds it as it was left.
  import { onMount, type Snippet } from "svelte";
  import { beforeNavigate, goto } from "$app/navigation";
  import { page } from "$app/state";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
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

  /** Each page's search, as it was left. The sidebar links to the bare page. */
  const left = new Map<string, string>();
  beforeNavigate(({ from, to, type, cancel }) => {
    if (from) left.set(from.url.pathname, location.search);
    const search = to && left.get(to.url.pathname);
    if (type !== "link" || !search || to.url.search || to.url.pathname === from?.url.pathname) return;
    cancel();
    void goto(to.url.pathname + search);
  });

  const build = $derived(dataStore.statuses.find((s) => s.channel === channel));
  /** "4.10.2-live.12881860" → "4.10.2". */
  const release = $derived(build?.version.split("-")[0] ?? "");
</script>

{#if ready && !channel}
  <NoGameData />
{:else}
  <div class="page">
    <SubPageHead title={page.url.pathname === "/catalog" ? "Items" : "Mission ships"}>
      {#if itemCatalog.prices && !itemCatalog.prices.fetchedAt}
        {#if itemCatalog.prices.online}
          <span class="note">{itemCatalog.prices.error ? "Shop prices could not be read" : "Reading shop prices…"}</span>
        {:else}
          <a class="note" href="/settings/online">Shop prices need online mode</a>
        {/if}
      {/if}
      {#if channel}<span class="note build">{channel.toUpperCase()} {release}</span>{/if}
    </SubPageHead>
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
