<script lang="ts">
  // Friends on Home: who is online now, the ones in the universe first.
  // Reads the store only; the checks run Rust-side (scfriends.rs).
  import { onMount } from "svelte";
  import { scFriendsStore, watchScFriends } from "$lib/state/scfriends.svelte";
  import { postAge } from "$lib/modules/devtracker/time";
  import FriendMark from "./FriendMark.svelte";
  import { PLACE, since } from "./model";

  const SHOWN = 5;
  onMount(() => watchScFriends());

  const view = $derived(scFriendsStore.view);
  const online = $derived(scFriendsStore.online);
  // One more than fits takes the last row's place, not a row of its own.
  const rows = $derived(online.length > SHOWN ? online.slice(0, SHOWN - 1) : online);
</script>

{#if view && !view.allowed}
  <p class="dim">Friends reads an unofficial API and is off. <a href="/friends">Turn it on</a></p>
{:else if view && scFriendsStore.current}
  {#if online.length}
    <ul>
      {#each rows as f (f.account_id)}
        <li>
          <FriendMark friend={f} size={26} />
          <span class="name">{f.name}</span>
          <span class="where">
            {PLACE[f.place!]}{#if f.since}<small>{since(f)}</small>{/if}
          </span>
        </li>
      {/each}
      {#if online.length > rows.length}
        <li><a class="more" href="/friends">{online.length - rows.length} more online</a></li>
      {/if}
    </ul>
  {:else}
    <p class="dim">Nobody is online.</p>
  {/if}
{:else if view?.error}
  <p class="dim">The last check didn't work. <a href="/friends">See why</a></p>
{:else if view?.read_at != null}
  <p class="dim">Checked {postAge(view.read_at, scFriendsStore.now)}, checking again.</p>
{:else if view}
  <p class="dim">Checking who is online…</p>
{/if}

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
  }
  li + li {
    border-top: 1px solid var(--border-soft);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--weight-medium);
    color: var(--text-strong);
  }
  .where {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  small {
    font-size: inherit;
    color: var(--text-faint);
  }
  .more {
    font-size: var(--text-small);
    color: var(--primary-text);
  }
  p {
    margin: 0;
  }
</style>
