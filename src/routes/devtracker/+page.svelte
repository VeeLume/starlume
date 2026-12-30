<script lang="ts">
  // Dev Tracker — CIG staff posts from Spectrum, chat included, filtered by
  // content. What reaches you and whom it follows is a page of its own.
  // Its patch-note threads go to the News page instead (an app page,
  // decision 2026-10-15). Renders the cached feed at once; the poll runs
  // Rust-side.
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
  import { onDestroy, onMount } from "svelte";
  import { Button, Switch } from "@veelume/ui";
  import { RefreshCw, X } from "lucide-svelte";
  import {
    devtrackerStore,
    markAllRead,
    refreshDevtracker,
    watchDevtracker,
  } from "$lib/state/devtracker.svelte";
  import { activityFor, activityLabel } from "$lib/state/activities.svelte";
  import GateNotice from "$lib/modules/devtracker/GateNotice.svelte";
  import PostItem from "$lib/modules/devtracker/PostItem.svelte";
  import ChatRun from "$lib/modules/devtracker/ChatRun.svelte";
  import { groupFeed } from "$lib/modules/devtracker/feed";
  import { dayLabel, postAge } from "$lib/modules/devtracker/time";

  let showFiltered = $state(false);
  // One account's posts (from the follow list), filtered-out ones included.
  const author = $derived.by(() => {
    const id = page.url.searchParams.get("author");
    return id ? { id, nickname: page.url.searchParams.get("name") ?? "this account" } : null;
  });

  const overview = $derived(devtrackerStore.overview);
  const gateOpen = $derived(overview?.gate.state === "open");
  const posts = $derived(
    (overview?.posts ?? []).filter((p) =>
      author ? p.author_id === author.id : showFiltered || p.shown,
    ),
  );

  const hiddenCount = $derived((overview?.posts ?? []).filter((p) => !p.shown).length);
  const filling = $derived(activityFor("devtracker", ""));

  // Day groups, newest first (posts arrive sorted); within a day, chat
  // runs collapse under one header and forum posts stay cards.
  const days = $derived.by(() => {
    const out: { label: string; posts: typeof posts }[] = [];
    for (const p of posts) {
      const label = dayLabel(p.time_ms);
      if (out.at(-1)?.label !== label) out.push({ label, posts: [] });
      out.at(-1)!.posts.push(p);
    }
    return out.map((d) => ({ label: d.label, items: groupFeed(d.posts) }));
  });

  let stop: (() => void) | undefined;
  onMount(() => (stop = watchDevtracker()));
  onDestroy(() => stop?.());
</script>

<div class="page">
  <SubPageHead title="Dev Tracker">
    {#if gateOpen}
      <span class="dim status">
        {#if filling}
          ⟳ {activityLabel(filling)}
        {:else if overview?.throttled_until}
          Spectrum is rate-limiting; paused for a moment
        {:else if overview?.fetched_at}
          Updated {postAge(overview.fetched_at * 1000)}
        {/if}
      </span>
      <Button variant="ghost" disabled={!overview?.unread} onclick={() => void markAllRead()}>
        Mark all read
      </Button>
      <Button
        variant="secondary"
        disabled={devtrackerStore.refreshing}
        title="Check for new posts"
        onclick={() => void refreshDevtracker()}
      >
        <RefreshCw size={14} /> Refresh
      </Button>
    {/if}
  </SubPageHead>

  {#if devtrackerStore.error}<p class="error">{devtrackerStore.error}</p>{/if}
  {#if overview?.last_error}
    <p class="error">The last check failed: {overview.last_error}</p>
  {/if}

  {#if !overview}
    <!-- First read of the local cache: a moment, no spinner. -->
  {:else if overview.gate.state === "closed"}
    <GateNotice reason={overview.gate.reason} />
  {:else}
    <div class="feed-tools">
      {#if author}
        <span class="chip">
          All posts by <strong>{author.nickname}</strong>, filtered-out included
          <button data-tip="Back to the feed" aria-label="Back to the feed" onclick={() => void goto("/devtracker")}><X size={13} /></button>
        </span>
        <span class="grow"></span>
      {/if}
      <label class="toggle" class:hidden={author}>
        <Switch
          label="Show filtered-out"
          checked={showFiltered}
          onchange={(v) => (showFiltered = v)}
        />
        Show filtered-out <span class="dim">({hiddenCount})</span>
      </label>
    </div>
    {#if posts.length === 0}
      <p class="dim">
        {#if overview.fetched_at}
          No staff posts in the last 30 days{showFiltered ? "" : " made it through the filter"}.
        {:else if !filling}
          Nothing read yet. The first check runs shortly, or press Refresh.
        {/if}
      </p>
    {/if}
    {#each days as day (day.label)}
      <h3 class="day">{day.label}</h3>
      {#each day.items as item (item.key)}
        {#if item.kind === "run"}
          <ChatRun run={item} />
        {:else}
          <PostItem post={item.post} />
        {/if}
      {/each}
    {/each}
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .status {
    font-size: var(--text-small);
  }
  .feed-tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px 2px 10px;
    border: 1px solid var(--accent-border);
    border-radius: var(--radius-pill);
    background: var(--accent-fill-faint);
    font-size: var(--text-small);
  }
  .chip button {
    display: inline-flex;
    color: var(--text-dim);
  }
  .chip button:hover {
    color: var(--primary-text);
  }
  .hidden {
    display: none;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: var(--text-small);
  }
  /* Sticky while its day scrolls by. */
  .day {
    position: sticky;
    top: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    padding: 14px 0 6px;
    background: var(--bg);
    font-family: var(--font-display);
    font-size: var(--text-small);
    font-weight: var(--weight-bold);
    color: var(--text-dim);
    text-transform: var(--label-transform);
    letter-spacing: 0.1em;
  }
  .day::after {
    content: "";
    flex: 1;
    height: 1px;
    background: var(--border);
  }
</style>
