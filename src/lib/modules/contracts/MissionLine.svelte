<script lang="ts">
  // A mission in the list: what kind of work, its name and how many versions
  // it has, where it is (or what stands in the way), the blueprints new to
  // you, pay over rep, and the time. One you cannot take is quieter.
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { sessionStore } from "$lib/state/session.svelte";
  import { lookOf } from "./look";
  import { minutesOf, payOf, reasonOf, span, whereText, type MissionRow, type You } from "./model";
  import Slots from "./Slots.svelte";

  let {
    row,
    selected,
    you,
    faction,
    odds = "",
    onclick,
  }: {
    row: MissionRow;
    selected: boolean;
    /** Null until your standing is read. */
    you: You | null;
    /** The list is one faction's, so the row need not name it. */
    faction: boolean;
    /** The chance of the blueprint the list is about, in the blueprints' place. */
    odds?: string;
    onclick: () => void;
  } = $props();

  const fmt = (n: number) => n.toLocaleString("en-US");
  const look = $derived(lookOf(row.work));
  const Icon = $derived(look.icon);
  const shut = $derived(row.standing !== null && row.standing !== "open");
  /** Of a version one gets first: the one from the lowest rank. */
  const reason = $derived(
    you && shut ? reasonOf(row, row.versions.reduce((a, b) => ((b.ladder?.lo ?? 0) < (a.ladder?.lo ?? 0) ? b : a)), you) : "",
  );
  // Under a rank's heading the rank is said already, so the row says where.
  const sub = $derived(
    (faction && row.standing === "higher" ? "" : reason) || (faction ? whereText(row.versions) : row.faction || whereText(row.versions) || row.work),
  );
  const known = $derived(blueprintsStore.fetchedAt != null);
  const fresh = $derived([...row.blueprints].filter((g) => !blueprintsStore.owns(g)).length);
  const low = $derived(Math.min(...row.versions.map((v) => payOf(v.m) ?? Infinity)));
  const time = $derived(minutesOf(row.versions[0].m, sessionStore.runMinutes));
</script>

<button type="button" class="mission" class:on={selected} class:shut data-open aria-pressed={selected} {onclick}>
  <span class="tile" style:--hue={look.hue} data-tip={row.work} role="img" aria-label={row.work}><Icon size={15} /></span>
  <span class="cell">
    <span class="title"><b><Slots text={row.title} /></b>{#if row.versions.length > 1}<small>{row.versions.length} versions</small>{/if}</span>
    <small>{sub}</small>
  </span>
  <span class="cell bp">
    {#if odds}
      <span>{odds}</span><small>to get it</small>
    {:else if row.blueprints.size}
      <span class:fresh={known && fresh} class:none={known && !fresh}>{known ? (fresh ? `${fresh} new` : "all yours") : row.blueprints.size}</span>
      <small>{row.blueprints.size === 1 ? "blueprint" : "blueprints"}</small>
    {/if}
  </span>
  <span class="cell right">
    {#if row.pay}
      <span class="wide">{low < row.pay ? `${fmt(low)} to ` : ""}{fmt(row.pay)}</span>
      <span class="slim">{low < row.pay ? "up to " : ""}{fmt(row.pay)}</span>
    {/if}
    {#if row.rep}<small>+{fmt(row.rep)} rep</small>{/if}
  </span>
  <span class="cell right time">
    {#if time}<span>{span(time.min)}</span>{#if time.yours}<small>yours</small>{/if}{/if}
  </span>
</button>

<style>
  .mission {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) 92px 164px 60px;
    column-gap: 14px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .mission:hover {
    background: var(--secondary);
  }
  .mission.on {
    background: var(--accent);
  }
  .mission:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  .cell {
    min-width: 0;
  }
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell > .title {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .title b {
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: var(--weight-semibold);
  }
  .title small {
    flex: none;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .right {
    text-align: right;
  }
  .cell > .slim {
    display: none;
  }
  .fresh {
    color: var(--hue-rose-text);
  }
  .none {
    color: var(--text-faint);
  }
  .shut {
    --slot-weight: 400;
  }
  .shut b,
  .shut .right > span {
    font-weight: 400;
    color: var(--text-dim);
  }
  .shut .tile {
    filter: saturate(0.25);
    opacity: 0.7;
  }
  /* A narrow list keeps the name readable: the mission itself has the rest. */
  @container missions (max-width: 619px) {
    .mission {
      grid-template-columns: 28px minmax(0, 1fr) 64px 104px;
      column-gap: 12px;
    }
    .time {
      display: none;
    }
    .cell > .wide {
      display: none;
    }
    .cell > .slim {
      display: block;
    }
  }
  @container missions (max-width: 439px) {
    .mission {
      grid-template-columns: 28px minmax(0, 1fr) 104px;
    }
    .bp {
      display: none;
    }
  }
</style>
