<script lang="ts">
  // A mission in the list: what kind of work, its name and how many versions
  // it has, who gives it and where (or what stands in the way), the blueprints
  // new to you, what you meet or carry, and time, rep and pay. One you cannot
  // take is quieter.
  import { Box, Hammer, User } from "lucide-svelte";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { sessionStore } from "$lib/state/session.svelte";
  import { lookOf } from "./look";
  import { cargoOf, meetingsOf, minutesOf, payOf, reasonOf, span, whereText, type MissionRow, type You } from "./model";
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
  const where = $derived(whereText(row.versions));
  // Under a rank's heading the rank is said already, so the row says where.
  const facts = $derived(
    reason && !(faction && row.standing === "higher" && where) ? [reason] : faction ? [where || row.work] : [row.faction || row.work, where].filter(Boolean),
  );
  const known = $derived(blueprintsStore.fetchedAt != null);
  const fresh = $derived([...row.blueprints].filter((g) => !blueprintsStore.owns(g)).length);
  const low = $derived(Math.min(...row.versions.map((v) => payOf(v.m) ?? Infinity)));
  const time = $derived(minutesOf(row.versions[0].m, sessionStore.runMinutes));

  /** As many waves as the column holds. */
  const WAVES = 8;
  const upTo = ({ min, max }: { min: number; max: number }) => `${min < max ? "up to " : ""}${fmt(max)}`;
  const cargo = $derived(cargoOf(row.versions[0].m));
  const meets = $derived(meetingsOf(row.versions[0].m));
  const tallest = $derived(Math.max(5, ...meets.waves.map((w) => w.max)));
</script>

<button type="button" class="mission" class:on={selected} class:shut data-open aria-pressed={selected} style:--hue={look.hue} {onclick}>
  <span class="tile" data-tip={row.work} role="img" aria-label={row.work}><Icon size={15} /></span>
  <span class="cell">
    <span class="title"><b><Slots text={row.title} /></b>{#if row.versions.length > 1}<small>{row.versions.length} versions</small>{/if}</span>
    <span class="facts">{#each facts as f, i (i)}<small>{f}</small>{/each}</span>
  </span>
  <span class="bp">
    {#if odds}
      <span class="new" data-tip="To get the blueprint">{odds}</span>
    {:else if row.blueprints.size && known && !fresh}
      <small>All yours</small>
    {:else if row.blueprints.size}
      <span class="new" class:unread={!known} data-tip={known ? "Blueprints new to you" : "Blueprints"}><Hammer size={13} />{known ? `${fresh} new` : row.blueprints.size}</span>
    {/if}
  </span>
  <span class="meet">
    {#if cargo.max}
      <Box size={20} strokeWidth={1.5} /><small>{upTo(cargo)} SCU</small>
    {:else if meets.waves.length}
      <span class="waves">{#each meets.waves.slice(0, WAVES) as w, i (i)}<i style:height="{Math.max(3, (w.max / tallest) * 20)}px"></i>{/each}</span>
      <small>{upTo(meets.ships)} {meets.ships.max === 1 ? "ship" : "ships"}</small>
    {:else if meets.onFoot.max}
      <User size={20} strokeWidth={1.5} /><small>{upTo(meets.onFoot)} on foot</small>
    {/if}
  </span>
  <span class="cell right time">
    {#if time}<span>{span(time.min)}</span>{#if time.yours}<small>yours</small>{/if}{/if}
  </span>
  <span class="cell right rep">
    {#if row.rep}<b>+{fmt(row.rep)}</b><small>rep</small>{/if}
  </span>
  <span class="cell right pay">
    {#if row.pay}<b>{fmt(row.pay)}</b>{/if}
    {#if low < row.pay}<small class="from">from {fmt(low)}</small>{/if}
    {#if row.rep}<small class="under">+{fmt(row.rep)} rep</small>{/if}
  </span>
</button>

<style>
  .mission {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 84px 84px 52px 58px 92px;
    column-gap: 14px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.3;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .mission:hover {
    background: var(--secondary);
  }
  .mission.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  .mission:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .on .tile {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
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
  }
  .title small {
    flex: none;
  }
  .cell > .facts {
    display: flex;
    gap: 14px;
  }
  .facts small {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .right {
    text-align: right;
  }
  .pay b {
    font-size: 1.125rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  .cell > .under {
    display: none;
  }
  .new {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 9px;
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
    color: var(--primary-text);
    background: color-mix(in oklab, var(--primary) 20%, var(--background));
  }
  .new.unread {
    color: var(--text-dim);
    background: var(--muted);
  }
  .meet {
    display: flex;
    flex-direction: column;
    gap: 2px;
    line-height: 1.15;
  }
  .meet > :global(svg) {
    color: color-mix(in oklab, var(--foreground) 62%, var(--background));
  }
  .waves {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 20px;
  }
  .waves i {
    width: 6px;
    border-radius: 1px 1px 0 0;
    background: color-mix(in oklab, var(--foreground) 52%, var(--background));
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
    opacity: 0.6;
  }
  /* A narrow list keeps the name readable: the mission itself has the rest. */
  @container rows (max-width: 759px) {
    .mission {
      grid-template-columns: 30px minmax(0, 1fr) 84px 52px 92px;
      column-gap: 12px;
    }
    .meet,
    .rep,
    .cell > .from {
      display: none;
    }
    .cell > .under {
      display: block;
    }
  }
  @container rows (max-width: 559px) {
    .mission {
      grid-template-columns: 30px minmax(0, 1fr) 80px 88px;
    }
    .time {
      display: none;
    }
  }
  @container rows (max-width: 439px) {
    .mission {
      grid-template-columns: 30px minmax(0, 1fr) 88px;
    }
    .bp {
      display: none;
    }
  }
</style>
