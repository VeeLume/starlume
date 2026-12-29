<script lang="ts">
  // Friends: your in-game friends, who is online first. The search is in the
  // URL (frontend rule 7); the list is the store's (rules 1, 2), read
  // Rust-side on its own timer (scfriends.rs).
  import { onMount } from "svelte";
  import { Bell, BellRing, RefreshCw } from "lucide-svelte";
  import { Button, createBrowseState } from "@veelume/ui";
  import type { ScFriend } from "$lib/bindings";
  import {
    refreshScFriends,
    scFriendsStore,
    setFriendNotify,
    watchScFriends,
  } from "$lib/state/scfriends.svelte";
  import { postAge } from "$lib/modules/devtracker/time";
  import FriendMark from "$lib/modules/friends/FriendMark.svelte";
  import GateNotice from "$lib/modules/friends/GateNotice.svelte";
  import ServerFriends from "$lib/modules/friends/ServerFriends.svelte";
  import { PLACE, matching, offline, online, ownHandle, seen, since } from "$lib/modules/friends/model";
  import { SHOW_UNRELEASED } from "$lib/unreleased";

  onMount(() => watchScFriends());

  const browse = createBrowseState({ q: { kind: "text" } });
  const view = $derived(scFriendsStore.view);
  const now = $derived(scFriendsStore.now);
  const friends = $derived(matching(view?.friends ?? [], browse.values.q));
  const on = $derived(online(friends));
  const off = $derived(offline(friends));
</script>

{#snippet bell(f: ScFriend)}
  <button
    type="button"
    class="bell"
    class:on={f.notify}
    aria-pressed={f.notify}
    aria-label="Notifications for {f.name}"
    title={f.notify
      ? "Notifies you when they come online or go offline"
      : "Notify me when they come online or go offline"}
    onclick={() => void setFriendNotify(f.account_id, !f.notify)}
  >
    {#if f.notify}<BellRing size={15} />{:else}<Bell size={15} />{/if}
  </button>
{/snippet}

{#snippet who(f: ScFriend)}
  <span class="who">
    <b>{f.name}</b>
    {#if ownHandle(f)}<small>{f.handle}</small>{/if}
  </span>
{/snippet}

<div class="page">
  <header>
    <h1>Friends</h1>
    <span class="grow"></span>
    {#if view?.allowed}
      {#if view.read_at != null}
        <span class="dim small" class:late={!scFriendsStore.current}>Checked {postAge(view.read_at, now)}</span>
      {/if}
      <Button variant="ghost" disabled={scFriendsStore.refreshing} onclick={() => void refreshScFriends()}>
        <RefreshCw size={14} /> Check now
      </Button>
    {/if}
  </header>

  {#if scFriendsStore.error}<p class="error">{scFriendsStore.error}</p>{/if}

  {#if view && !view.allowed}
    <GateNotice />
  {:else if view}
    {#if view.error}<p class="error">{view.error}</p>{/if}
    {#if view.read_at == null}
      {#if !view.error}<p class="dim">Reading your friends list…</p>{/if}
    {:else if view.friends.length === 0}
      <p class="dim">Your in-game friends list is empty.</p>
    {:else}
      <input
        class="input search"
        type="search"
        placeholder="Find a friend"
        aria-label="Find a friend"
        value={browse.values.q}
        oninput={(e) => browse.set("q", e.currentTarget.value)}
      />

      <section>
        <h2 class="label">{scFriendsStore.current ? "Online" : "Online at the last check"} <span class="n">{on.length}</span></h2>
        {#if on.length}
          <ul class="tiles">
            {#each on as f (f.account_id)}
              <li class="tile">
                <FriendMark friend={f} size={38} />
                <div class="text">
                  {@render who(f)}
                  <span class="where">
                    {PLACE[f.place!]}{#if f.since}<small>{since(f)}</small>{/if}
                  </span>
                </div>
                {@render bell(f)}
              </li>
            {/each}
          </ul>
        {:else}
          <p class="dim">{browse.values.q ? "Nobody by that name." : "Nobody."}</p>
        {/if}
      </section>

      {#if off.length}
        <section>
          <h2 class="label">Offline <span class="n">{off.length}</span></h2>
          <ul class="rows">
            {#each off as f (f.account_id)}
              <li>
                <FriendMark friend={f} size={24} />
                {@render who(f)}
                {#if f.last_seen}<small class="seen">{seen(f, now)}</small>{/if}
                {@render bell(f)}
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
  {/if}

  {#if SHOW_UNRELEASED}
    <div class="server"><ServerFriends /></div>
  {/if}
</div>

<style>
  .page {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
  }
  h1,
  p {
    margin: 0;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: var(--text-small);
  }
  .late {
    color: var(--warning-text);
  }
  .search {
    width: min(100%, 280px);
  }
  h2 {
    margin: 0 0 8px;
  }
  .n {
    margin-left: 4px;
    font-family: var(--font-mono);
    letter-spacing: 0;
    color: var(--text-faint);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
  }
  .tiles {
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px;
  }
  .tile {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding: 10px 8px 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .who b,
  .who small {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Short of room, the handle gives way first. */
  .who small {
    flex-shrink: 1000;
  }
  .who b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  small {
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .where {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .rows {
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    column-gap: 22px;
  }
  .rows li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    height: 36px;
    border-bottom: 1px solid var(--border-soft);
    content-visibility: auto;
    contain-intrinsic-height: 36px;
  }
  .rows b {
    font-weight: var(--weight-normal);
    color: var(--text-dim);
  }
  .seen {
    flex: none;
  }
  .bell {
    all: unset;
    box-sizing: border-box;
    flex: none;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    cursor: pointer;
    color: var(--text-faint);
  }
  .bell:hover {
    color: var(--text);
    background: color-mix(in srgb, var(--text) 6%, transparent);
  }
  .bell.on {
    color: var(--primary-text);
  }
  .bell:focus-visible {
    outline: 2px solid var(--primary);
  }
  .server {
    margin-top: 24px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
  }
</style>
