<script lang="ts">
  // Session Log on Home, in the shape of the Game status hero beside it: the
  // ship you fly (or flew last) as the picture, one large figure, and the
  // balance of the last 30 days as the ground it stands on. While a session
  // runs it says what is true now; otherwise what the last one came to.
  //
  // Reads the session store only (frontend rules 1, 2): local memory and one
  // small file Rust-side, and the ship's picture from what was downloaded
  // before, so Home starts no fetch. Draws its own frame (frameless).
  import Pill from "$lib/components/Pill.svelte";
  import { onMount } from "svelte";
  import { ArrowRight } from "lucide-svelte";
  import RichText from "$lib/components/catalog/RichText.svelte";
  import { loadNames, loadShips, sessionStore, watchSession } from "$lib/state/session.svelte";
  import GraphTip from "./GraphTip.svelte";
  import { amount, dayTime, duration, namesFrom, readSession } from "./model";
  import {
    balanceLine,
    compact,
    daysAgo,
    defaultChannel,
    isShort,
    ofChannel,
    played,
    stretchOf,
    tipAt,
  } from "./stretch";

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
  const running = $derived(sessionStore.running);
  /** The newest session that came to something, else the newest. */
  const last = $derived(history?.find((s) => !isShort(s, now)) ?? history?.[0] ?? null);
  /** What the card is about. */
  const shown = $derived(live && running ? running : last);

  const channel = $derived(shown?.channel ?? defaultChannel(history ?? []));
  const month = $derived(
    stretchOf(
      ofChannel([...(running ? [running] : []), ...(history ?? [])], channel),
      "30",
      now,
    ),
  );

  // The ship sat in now, else the one flown longest in the session.
  const shipClass = $derived.by(() => {
    if (live) {
      for (let i = live.timeline.length - 1; i >= 0; i--) {
        const kind = live.timeline[i].kind;
        if (kind.type === "vehicle_entered") return kind.class_name;
      }
      return null;
    }
    return shown?.digest.ships.find((s) => s.ms > 60_000)?.class_name ?? null;
  });
  $effect(() => {
    if (shipClass) void loadShips(channel, [shipClass]);
  });
  const ship = $derived(shipClass ? sessionStore.ship(shipClass) : null);

  let ground = $state<HTMLElement | null>(null);
  const W = 400;
  const H = 64;
  const line = $derived(balanceLine(month.balance, month.from, month.to, W, H));
  const balance = $derived(month.balance.at(-1)?.value ?? null);
  const risen = $derived(month.risen ?? 0);

  const sourcesOff = $derived(
    sessionStore.state != null && !sessionStore.state.log_enabled && !sessionStore.state.telemetry_enabled,
  );
  const href = $derived(live ? "/session?s=now" : "/session");
</script>

<section class="hero" class:live={!!live}>
  {#if ship?.picture}<img src={ship.picture} alt="" />{/if}
  <div class="body">
    <header>
      {#if live}
        <p class="label">Session</p>
        <Pill dot label="Running" tone="success" />
      {:else}
        <p class="label">Last session</p>
        {#if shown}
          <span class="when" data-tip={dayTime(shown.started_at)}>{daysAgo(shown.started_at, now)}</span>
        {/if}
      {/if}
      <a class="open" {href}>Open <ArrowRight size={13} /></a>
    </header>

    {#if shown}
      <a class="lead" href={live ? "/session?s=now" : `/session?s=${encodeURIComponent(shown.id)}`}>
        <span class="fig">{duration(played(shown, now))}</span>
        <span class="name">
          {#if live && st}
            {#if st.ship.aboard}{st.ship.aboard.name}{:else if st.where}{st.where.name === null || st.where.leftAt != null
                ? (st.where.system ?? "Under way")
                : st.where.name}{/if}
          {:else}
            {ship?.name ?? ""}
          {/if}
        </span>
      </a>
      {#if live}
        <!-- Always there: a mission coming or going moves nothing. -->
        <p class="mission">
          {#if st?.mission.running}<RichText text={st.mission.running.title} />{/if}
        </p>
      {/if}
      <dl class="facts">
        {#if shown.net !== 0}
          <div>
            <dt>{shown.net > 0 ? "Earned" : "Spent"}</dt>
            <dd class:plus={shown.net > 0}>{amount(Math.abs(shown.net))} <small>aUEC</small></dd>
          </div>
        {/if}
        {#if shown.missions_completed > 0}
          <div><dt>Missions</dt><dd>{shown.missions_completed}</dd></div>
        {/if}
        {#if shown.ships_destroyed > 0}
          <div><dt>Destroyed</dt><dd>{shown.ships_destroyed}</dd></div>
        {/if}
      </dl>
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
  </div>

  {#if line && balance !== null}
    <a class="ground" bind:this={ground} href="/session" aria-label="The last 30 days">
      <span>Balance <b>{compact(balance)}</b></span>
      <span><b class:plus={risen > 0}>{risen > 0 ? "+" : ""}{compact(risen)}</b> in 30 days</span>
      <span class="graph">
        <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
          <path class="area" d={line.area} />
          <path class="line" d={line.line} />
        </svg>
        <GraphTip host={ground} read={(pos) => tipAt(month.balance, month.from, month.to, pos)} />
      </span>
    </a>
  {/if}
</section>

<style>
  .hero {
    --hue: var(--primary);
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    border: 1px solid color-mix(in srgb, var(--hue) 28%, var(--border));
    border-radius: var(--radius-lg);
    background: linear-gradient(
      135deg,
      color-mix(in srgb, var(--hue) 11%, var(--bg-raised)),
      var(--bg-raised) 60%
    );
    overflow: hidden;
  }
  .live {
    --hue: var(--success);
  }
  img {
    position: absolute;
    top: 0;
    right: 0;
    width: 74%;
    height: 170px;
    object-fit: cover;
    -webkit-mask-image: linear-gradient(90deg, transparent 4%, #000 70%),
      linear-gradient(180deg, #000 55%, transparent);
    -webkit-mask-composite: source-in;
    mask-image: linear-gradient(90deg, transparent 4%, #000 70%),
      linear-gradient(180deg, #000 55%, transparent);
    mask-composite: intersect;
  }
  .body {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 16px 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 24px;
  }
  .label,
  .mission {
    margin: 0;
  }
  .open {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--bg-sunk) 62%, transparent);
    font-size: var(--text-small);
    color: var(--primary-text);
    text-decoration: none;
  }
  .lead {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-top: 12px;
    text-decoration: none;
    text-shadow: 0 1px 8px var(--bg-sunk);
  }
  .fig {
    font-family: var(--font-display);
    font-size: 2.2rem;
    font-weight: var(--weight-bold);
    line-height: 1;
    color: color-mix(in srgb, var(--hue) 45%, var(--text-strong));
    white-space: nowrap;
  }
  .name {
    min-height: 1.3em;
    font-size: 1.05rem;
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
  }
  .mission {
    min-height: 1.5em;
    line-height: 1.5;
    font-size: var(--text-small);
    color: var(--text);
    text-shadow: 0 1px 6px var(--bg-sunk);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .when {
    font-size: var(--text-small);
    color: var(--text-dim);
    text-shadow: 0 1px 6px var(--bg-sunk);
  }
  /* Each figure under its own word. */
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 26px;
    min-height: 40px;
    margin: 8px 0 4px;
  }
  .facts dt {
    font-size: var(--text-small);
    line-height: 1.3;
    color: var(--text-dim);
  }
  .facts dd {
    margin: 1px 0 0;
    font-family: var(--font-mono);
    font-size: 1rem;
    font-weight: var(--weight-medium);
    line-height: 1.3;
    color: var(--text-strong);
  }
  .facts dd.plus {
    color: var(--success-text);
  }
  .facts small {
    font-family: var(--font-sans);
    font-size: var(--text-small);
    font-weight: var(--weight-normal);
    color: var(--text-dim);
  }
  /* The balance is the card's floor: it runs to all three edges. */
  .ground {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px 12px;
    margin-top: auto;
    padding: 0 16px;
    font-size: var(--text-small);
    color: var(--text-dim);
    text-decoration: none;
  }
  .ground b {
    font-family: var(--font-mono);
    font-weight: var(--weight-medium);
    color: var(--text);
  }
  .ground b.plus {
    color: var(--success-text);
  }
  .graph {
    position: relative;
    grid-column: 1 / -1;
    height: 64px;
    margin: 0 -16px;
  }
  .graph svg {
    display: block;
    width: 100%;
    height: 100%;
  }
  .area {
    fill: color-mix(in srgb, var(--primary) 16%, transparent);
  }
  .line {
    fill: none;
    stroke: var(--primary);
    stroke-width: 2;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
</style>
