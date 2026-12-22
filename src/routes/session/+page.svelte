<script lang="ts">
  // Session Log: the sessions of a timeframe down the left, and on the right
  // what they add up to (Overview) or one of them (SessionView, `?s=<id>`,
  // `?s=now` for the running one). Channel, timeframe and the open session
  // are in the URL (frontend rule 7), so back returns to the last one.
  // Reads the session store only (rules 1, 2).
  import { onMount } from "svelte";
  import { Segmented, createBrowseState } from "@veelume/ui";
  import { channelHue } from "$lib/channels";
  import { sessionStore, watchSession } from "$lib/state/session.svelte";
  import Overview from "$lib/modules/session/Overview.svelte";
  import SessionRail from "$lib/modules/session/SessionRail.svelte";
  import SessionView from "$lib/modules/session/SessionView.svelte";
  import { MEASURES, type Measure } from "$lib/modules/session/StretchChart.svelte";
  import {
    SPANS,
    channels,
    defaultChannel,
    ofChannel,
    stretchOf,
    type Span,
  } from "$lib/modules/session/stretch";

  const browse = createBrowseState({
    s: { kind: "one", default: "", narrows: false },
    ch: { kind: "one", default: "", narrows: false },
    days: { kind: "one", default: "30", narrows: false },
    chart: { kind: "one", default: "balance", narrows: false },
  });

  // The running session's figures grow; nothing else here needs a clock.
  let now = $state(Date.now());
  onMount(() => {
    const stop = watchSession();
    const tick = setInterval(() => (now = Date.now()), 30_000);
    return () => {
      stop();
      clearInterval(tick);
    };
  });

  const open = $derived(browse.values.s);
  const history = $derived(sessionStore.history);
  const running = $derived(sessionStore.running);
  /** The running session counts like a finished one. */
  const all = $derived([
    ...(running ? [running] : []),
    ...(history ?? []).filter((s) => s.id !== running?.id),
  ]);
  const played = $derived(channels(all));
  /** The picked channel, else the open session's own, else the usual one. */
  const channel = $derived(
    played.includes(browse.values.ch)
      ? browse.values.ch
      : ((open === "now" ? running : all.find((s) => s.id === open))?.channel ??
          defaultChannel(all)),
  );
  const span = $derived<Span>(SPANS.find((s) => s.value === browse.values.days)?.value ?? "30");
  const measure = $derived<Measure>(MEASURES.find((m) => m === browse.values.chart) ?? "balance");
  const stretch = $derived(stretchOf(ofChannel(all, channel), span, now));

  /** Opens a session (or, for "", the overview) and keeps the rest. */
  function hrefOf(id: string): string {
    const params = new URLSearchParams();
    if (browse.values.ch) params.set("ch", browse.values.ch);
    if (measure !== "balance") params.set("chart", measure);
    if (span !== "30") params.set("days", span);
    if (id) params.set("s", id);
    const query = params.toString();
    return query ? `/session?${query}` : "/session";
  }

  let scrollTo = $state<{ from: number; tick: number } | null>(null);
</script>

<div class="page">
  <header>
    <h1>Session Log</h1>
    <span class="grow"></span>
    {#if played.length > 1}
      <div class="pills" role="group" aria-label="Channel">
        {#each played as c (c)}
          <button
            type="button"
            class="pill"
            class:active={c === channel}
            aria-pressed={c === channel}
            style:--hue={channelHue(c)}
            onclick={() => browse.setMany({ ch: c, s: "" })}><i></i>{c}</button
          >
        {/each}
      </div>
    {/if}
    <Segmented options={SPANS} value={span} onchange={(v) => browse.set("days", v)} />
  </header>
  {#if sessionStore.error}
    <p class="error">{sessionStore.error}</p>
  {/if}

  <div class="cols">
    <aside>
      <SessionRail
        sessions={stretch.sessions.filter((s) => s.id !== running?.id)}
        {running}
        {open}
        {now}
        {hrefOf}
        {scrollTo}
      />
    </aside>
    <div class="pane" class:scrolls={open === ""}>
      {#if open !== ""}
        {#key open}
          <SessionView id={open === "now" ? null : open} />
        {/key}
      {:else if history && all.length === 0}
        <p class="dim">
          {#if sessionStore.state && !sessionStore.state.log_enabled && !sessionStore.state.telemetry_enabled}
            Nothing is read yet. Turn on Game.log or telemetry in
            <a href="/settings/game-data">Settings</a>.
          {:else}
            No session yet. One starts when the game does.
          {/if}
        </p>
      {:else if history}
        <Overview
          {stretch}
          {channel}
          {measure}
          {now}
          {hrefOf}
          onmeasure={(m) => browse.set("chart", m)}
          onday={(from) => (scrollTo = { from, tick: (scrollTo?.tick ?? 0) + 1 })}
        />
      {/if}
    </div>
  </div>
</div>

<style>
  .page {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 14px;
  }
  h1 {
    margin: 0;
    line-height: 1;
  }
  .grow {
    flex: 1;
  }
  .pill i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--hue, var(--text-faint));
  }
  .cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 250px minmax(0, 1fr);
    gap: 18px;
  }
  aside,
  .pane {
    min-width: 0;
    min-height: 0;
  }
  aside {
    display: flex;
    flex-direction: column;
  }
  aside > :global(*) {
    flex: 1;
  }
  .scrolls {
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  /* Too narrow for both: the list sits above, short, over what is open. */
  @container (width < 820px) {
    .cols {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: 170px minmax(0, 1fr);
    }
  }
</style>
