<script module lang="ts">
  import Self from "./HomeCard.svelte";
  export { card };
</script>

<script lang="ts">
  // Friends on Home: who is online now, the ones in the universe first.
  // Reads the store only; the checks run Rust-side (scfriends.rs).
  import { Card, ShortList } from "@veelume/ui";
  import { onMount } from "svelte";
  import { scFriendsStore, watchScFriends } from "$lib/state/scfriends.svelte";
  import { postAge } from "$lib/modules/devtracker/time";
  import FriendMark from "./FriendMark.svelte";
  import { PLACE, since } from "./model";

  onMount(() => watchScFriends());

  const view = $derived(scFriendsStore.view);
  const online = $derived(scFriendsStore.online);
  const rows = $derived(online.map((f) => ({ key: String(f.account_id), title: f.name, href: "/friends", friend: f })));
</script>

{#snippet card()}<Self />{/snippet}

<Card flush>
  {#if view && !view.allowed}
    <p class="dim">Friends reads an unofficial API and is off. <a href="/friends">Turn it on</a></p>
  {:else if view && scFriendsStore.current}
    <ShortList {rows} allHref="/friends" empty="No friends are online.">
      {#snippet row({ friend: f })}
        <FriendMark friend={f} size={28} />
        <span class="txt">
          <span class="name">{f.name}</span>
          <span class="where">
            {PLACE[f.place!]}{#if f.since}<small>{since(f)}</small>{/if}
          </span>
        </span>
      {/snippet}
    </ShortList>
  {:else if view?.error}
    <p class="dim">The last check didn't work. <a href="/friends">See why</a></p>
  {:else if view?.read_at != null}
    <p class="dim">Checked {postAge(view.read_at, scFriendsStore.now)}, checking again.</p>
  {:else if view}
    <p class="dim">Checking who is online…</p>
  {/if}
</Card>

<style>
  .txt {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .name {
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
    font-size: var(--type-caption);
    color: var(--text-dim);
  }
  small {
    font-size: inherit;
    color: var(--text-faint);
  }
  p {
    margin: 0;
    padding: var(--gap) var(--pad);
  }
</style>
