<script lang="ts">
  // Session Log on Home: what is true right now while a session runs, the
  // last session once it is over, and what the last seven days add up to.
  // Reads the session store only (frontend rules 1, 2); the store's reads
  // are local memory and disk reads Rust-side, so Home starts no fetch.
  import { onMount } from "svelte";
  import RichText from "$lib/components/catalog/RichText.svelte";
  import { loadNames, sessionStore, watchSession } from "$lib/state/session.svelte";
  import {
    amount,
    count,
    dayTime,
    duration,
    namesFrom,
    readSession,
    sessionLength,
    signed,
    stretchOf,
  } from "./model";

  // A live session's figures grow; nothing else here needs a clock.
  let now = $state(Date.now());
  onMount(() => {
    const stop = watchSession();
    const tick = setInterval(() => (now = Date.now()), 30_000);
    return () => {
      stop();
      clearInterval(tick);
    };
  });

  const current = $derived(sessionStore.current);
  const live = $derived(current?.live ? current : null);
  $effect(() => {
    if (live) void loadNames(live);
  });
  const st = $derived(
    live ? readSession(live, namesFrom(sessionStore.names(live)), now).status : null,
  );

  const history = $derived(sessionStore.history);
  /** The newest finished session. */
  const last = $derived(history?.[0] ?? null);
  const week = $derived(history ? stretchOf(history, now) : null);

  const sourcesOff = $derived(
    sessionStore.state != null && !sessionStore.state.log_enabled && !sessionStore.state.telemetry_enabled,
  );
</script>

{#if live && st}
  <p class="label">
    Running <span class="mono">{duration(sessionLength(live, now))}</span>
  </p>
  <div class="stat-tiles two now">
    <div class="stat-tile">
      {#if st.where}
        <b>{st.where.leftAt != null ? (st.where.system ?? "Under way") : st.where.name}</b>
      {:else}
        <b class="quiet">–</b>
      {/if}
      <span>where</span>
    </div>
    <div class="stat-tile">
      <b class:quiet={!st.ship.aboard && !st.ship.last} title={st.ship.aboard?.name}>
        {st.ship.aboard ? st.ship.aboard.name : st.ship.last ? "On foot" : "–"}
      </b>
      <span>ship</span>
    </div>
    <div class="stat-tile">
      {#if st.mission.running}
        <b title={st.mission.running.title}><RichText text={st.mission.running.title} /></b>
      {:else}
        <b class="quiet">–</b>
      {/if}
      <span>mission</span>
    </div>
    <div class="stat-tile">
      <b class:quiet={!live.wallet?.latest}>
        {live.wallet?.latest ? amount(live.wallet.latest.balance) : "–"}
      </b>
      <span>aUEC{#if live.wallet?.opening}, net {signed(live.wallet.net)}{/if}</span>
    </div>
  </div>
{:else if last}
  <p class="label">
    Last session <a href="/session?s={encodeURIComponent(last.id)}">{dayTime(last.started_at)}</a>
  </p>
  <div class="stat-tiles two">
    <div class="stat-tile">
      <b>{duration(sessionLength(last, last.ended_at ?? last.started_at))}</b><span>played</span>
    </div>
    <div class="stat-tile"><b>{last.missions_completed}</b><span>missions done</span></div>
    <div class="stat-tile">
      <b class:plus={last.net > 0}>{signed(last.net)}</b><span>aUEC net</span>
    </div>
    <div class="stat-tile">
      <b class:quiet={last.latest_balance == null}>
        {last.latest_balance != null ? amount(last.latest_balance) : "–"}
      </b>
      <span>aUEC balance</span>
    </div>
  </div>
{:else if history}
  <p class="dim">
    {#if sourcesOff}
      Nothing is read yet. Turn on Game.log or telemetry in
      <a href="/settings/game-data">Settings</a>.
    {:else}
      No session yet. One starts when the game does.
    {/if}
  </p>
{/if}

{#if week && week.sessions > 0}
  <p class="label">Last 7 days <span class="beside">{count(week.sessions, "session")}</span></p>
  <div class="stat-tiles week">
    <div class="stat-tile"><b>{duration(week.played)}</b><span>played</span></div>
    <div class="stat-tile"><b>{week.missions}</b><span>missions done</span></div>
    <div class="stat-tile"><b class:plus={week.net > 0}>{signed(week.net)}</b><span>aUEC net</span></div>
  </div>
{/if}

<style>
  p {
    margin: 0;
  }
  .label {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .label a,
  .beside {
    color: var(--text-dim);
    text-transform: none;
    letter-spacing: 0;
  }
  /* A figure is never cut: narrow cards wrap the tiles instead. */
  .week .stat-tile {
    flex-basis: 116px;
  }
  /* Names and balances need room: two tiles a row. */
  .two .stat-tile {
    flex-basis: 45%;
  }
  /* Names are text, not figures: smaller, one line, whole on hover. */
  .now b {
    font-size: 0.85rem;
    line-height: 1.5rem;
  }
  /* The tile's label style reaches every span in it; a title is none. */
  .now b :global(*) {
    display: inline;
    font: inherit;
    color: inherit;
    text-transform: none;
    letter-spacing: 0;
    white-space: nowrap;
  }
  .quiet {
    color: var(--text-faint);
  }
  .plus {
    color: var(--good);
  }
</style>
