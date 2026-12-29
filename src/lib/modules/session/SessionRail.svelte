<script lang="ts">
  // The sessions of the timeframe, by day, beside whatever is open: the
  // overview, the running session or a past one. One click between any two.
  // Starts that came to nothing fold into one line per day.
  import { createExpansion } from "@veelume/ui";
  import type { SessionSummary } from "$lib/bindings";
  import { clock, count, missingSources, signed } from "./model";
  import { byDay, hours, played } from "./stretch";

  let {
    sessions,
    running,
    open,
    now,
    hrefOf,
    scrollTo = null,
  }: {
    /** Newest first, without the running one. */
    sessions: SessionSummary[];
    running: SessionSummary | null;
    /** What is open: "" the overview, "now", or a session's id. */
    open: string;
    now: number;
    hrefOf: (id: string) => string;
    /** A day to bring into view (its midnight, and a tick per request). */
    scrollTo?: { from: number; tick: number } | null;
  } = $props();

  const days = $derived(byDay(sessions, now));
  const unfolded = createExpansion("many");

  let list = $state<HTMLElement | null>(null);
  $effect(() => {
    if (!scrollTo) return;
    // A week's bar has no day of its own: its newest day in the list.
    const target = [...days].reverse().find((d) => d.day >= scrollTo.from);
    list
      ?.querySelector(`[data-day="${target?.day}"]`)
      ?.scrollIntoView({ block: "start" });
  });

  const dayName = (at: number) =>
    new Date(at).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
  const about = (s: SessionSummary) =>
    [
      count(s.missions_completed, "mission"),
      `${s.ships_destroyed} destroyed`,
      s.build && `build ${s.build}`,
      missingSources(s.sources),
    ]
      .filter(Boolean)
      .join(", ");
</script>

{#snippet line(s: SessionSummary, quiet: boolean)}
  <a class="se" class:quiet class:on={open === s.id} href={hrefOf(s.id)} data-tip={about(s)}>
    <span class="t">{clock(s.started_at)}</span>
    <span class="d">{hours(played(s, now))}</span>
    <span class="v" class:plus={s.net > 0}>{s.net === 0 ? "" : signed(s.net)}</span>
  </a>
{/snippet}

<nav class="rail" aria-label="Sessions">
  <a class="head" class:on={open === ""} href={hrefOf("")}>Overview</a>
  {#if running}
    <a class="head" class:on={open === "now"} href={hrefOf("now")}>
      <i class="live"></i>Running now <span>{hours(played(running, now))}</span>
    </a>
  {/if}
  <div class="days" bind:this={list}>
    {#each days as g (g.day)}
      <section data-day={g.day}>
        <h3>{dayName(g.day)}<span>{hours(g.played)}</span></h3>
        {#each g.sessions as s (s.id)}{@render line(s, false)}{/each}
        {#if g.short.length > 0}
          {@const key = String(g.day)}
          {#if unfolded.has(key) || g.short.some((s) => s.id === open)}
            {#each g.short as s (s.id)}{@render line(s, true)}{/each}
          {:else}
            <button type="button" class="se quiet more" onclick={() => unfolded.toggle(key)}>
              {count(g.short.length, "short start")}
            </button>
          {/if}
        {/if}
      </section>
    {:else}
      <p class="none">No session in this time.</p>
    {/each}
  </div>
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
  }
  .head,
  .se {
    border-radius: 6px;
    color: var(--text);
    text-decoration: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    font-size: 0.9rem;
    font-weight: var(--weight-semibold);
  }
  .head span {
    margin-left: auto;
    font-size: var(--text-small);
    font-weight: var(--weight-normal);
    color: var(--text-dim);
  }
  .live {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--success) 22%, transparent);
  }
  .days {
    flex: 1;
    min-height: 0;
    margin-top: 8px;
    padding-right: 6px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  section {
    padding-bottom: 10px;
    content-visibility: auto;
    contain-intrinsic-size: auto 90px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    margin: 0;
    padding: 4px 10px;
    font-family: var(--font-sans);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    color: var(--text-dim);
  }
  h3 span {
    font-weight: var(--weight-normal);
    color: var(--text-faint);
  }
  .se {
    display: grid;
    grid-template-columns: 44px 52px minmax(0, 1fr);
    gap: 8px;
    align-items: baseline;
    width: 100%;
    padding: 4px 10px;
    font-size: 0.82rem;
  }
  .t,
  .v {
    font-family: var(--font-mono);
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
  }
  .t,
  .d {
    color: var(--text-dim);
    white-space: nowrap;
  }
  .v {
    text-align: right;
    white-space: nowrap;
  }
  .v.plus {
    color: var(--success-text);
  }
  .quiet .t,
  .quiet .d,
  .more {
    color: var(--text-faint);
  }
  .more {
    display: block;
    border: 0;
    background: none;
    font: inherit;
    font-size: var(--text-small);
    text-align: left;
    cursor: pointer;
  }
  .head:hover:not(.on),
  .se:hover:not(.on) {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .on {
    background: var(--accent-fill);
  }
  .none {
    margin: 0;
    padding: 6px 10px;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
</style>
