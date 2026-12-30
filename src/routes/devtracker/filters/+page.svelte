<script lang="ts">
  // What reaches you from the Dev Tracker, and whom it follows: the module's
  // settings live with it, not in Settings.
  import { goto } from "$app/navigation";
  import { onMount } from "svelte";
  import { Switch } from "@veelume/ui";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
  import FollowList from "$lib/modules/devtracker/FollowList.svelte";
  import { devtrackerStore, setNotifyOps, watchDevtracker } from "$lib/state/devtracker.svelte";

  const overview = $derived(devtrackerStore.overview);
  onMount(() => watchDevtracker());

  const viewAuthor = (id: string, name: string) => void goto(`/devtracker?${new URLSearchParams({ author: id, name })}`);
</script>

<div class="page">
  <SubPageHead title="Filters and follows" />
  {#if devtrackerStore.error}<p class="error">{devtrackerStore.error}</p>{/if}
  {#if overview}
    <section class="card settings">
      <div class="row">
        <div>
          <div>Notify about ops posts</div>
          <div class="dim">
            Maintenance, PTU waves, hotfixes, known issues: a notification when a new post carries
            one, even while Starlume sits in the tray.
          </div>
        </div>
        <Switch
          label="Notify about ops posts"
          checked={overview.notify_ops}
          onchange={(v) => void setNotifyOps(v)}
        />
      </div>
      <p class="dim filter-note">
        The content filter keeps every forum post, and the staff chat that carries game news: patch
        and PTU talk, versions and builds, maintenance, known issues, “the team is investigating”.
        It drops greetings, moderation and channel policing. It gets about nine in ten right; “Show
        filtered-out” on the feed shows what it dropped.
      </p>
    </section>
    <h2>Follow list</h2>
    <FollowList onview={viewAuthor} />
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .settings .row {
    display: flex;
    align-items: center;
    gap: 16px;
    justify-content: space-between;
  }
  .filter-note {
    margin: 12px 0 0;
    max-width: 75ch;
  }
  h2 {
    font-size: 1rem;
    margin: 12px 0 0;
  }
</style>
