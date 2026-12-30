<script lang="ts">
  // One mission beside the list: what stands in the way, what a run gives, its
  // versions to pick from, and then what the game knows of the picked one. The
  // one raised thing on the page.
  import { Button } from "@veelume/ui";
  import { ArrowLeft } from "lucide-svelte";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import type { MissionEntryView } from "$lib/bindings";
  import RichText from "$lib/components/catalog/RichText.svelte";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { addMissionPlan, plansStore } from "$lib/state/plans.svelte";
  import { sessionStore } from "$lib/state/session.svelte";
  import { standingStore } from "$lib/state/standing.svelte";
  import { lookOf } from "./look";
  import {
    briefing,
    countsPoints,
    gateProgress,
    meetingsOf,
    minutesOf,
    missionTitle,
    nameOf,
    ownRep,
    payOf,
    rangeText,
    reasonOf,
    regionKey,
    runsOf,
    span,
    whereText,
    windowText,
    type MissionRow,
    type MissionVersion,
    type You,
  } from "./model";
  import Slots from "./Slots.svelte";

  let {
    row,
    version,
    you,
    factionName,
    blueprint = "",
    onversion,
    onopen,
    ongate,
    onback = undefined,
  }: {
    row: MissionRow;
    version: MissionVersion;
    /** Null until your standing is read. */
    you: You | null;
    /** A faction's name by its record. */
    factionName: (guid: string | null) => string | undefined;
    /** The blueprint the list is about. */
    blueprint?: string;
    onversion: (id: string) => void;
    /** Another mission, by its id. */
    onopen: (id: string) => void;
    /** Everything that counts toward one of its gates. */
    ongate: (id: string, gate: number) => void;
    /** Back to the list, where the mission stands in its place. */
    onback?: () => void;
  } = $props();

  /** A text this long is cut to its first lines. */
  const LONG = 330;
  const SHIPS = 8;
  const WAYS = 4;
  let all = $state(false);
  let everyShip = $state(false);
  let box = $state<HTMLElement>();
  // Another mission begins at its top, cut again; another version of the same
  // one stays where it is.
  $effect(() => {
    void row.key;
    all = false;
    everyShip = false;
    if (box) box.scrollTop = 0;
  });

  const fmt = (n: number) => n.toLocaleString("en-US");
  const range = (a: number, b: number) => (a === b ? fmt(a) : `${fmt(a)} to ${fmt(b)}`);
  const waves = (all: string[]) => {
    const names = [...new Set(all)];
    return names.length <= 3 ? names.join(", ") : `${names.slice(0, 2).join(", ")} and ${names.length - 2} more`;
  };
  const perMinute = (n: number, min: number) => (n / min >= 100 ? fmt(Math.round(n / min)) : (n / min).toFixed(1));

  const m = $derived(version.m);
  const look = $derived(lookOf(row.work));
  const Icon = $derived(look.icon);
  const reason = $derived(row.event ? "Only offered while its event runs" : you ? reasonOf(row, version, you) : "");
  const time = $derived(minutesOf(m, sessionStore.runMinutes));
  const pay = $derived(payOf(m));
  const rep = $derived(ownRep(m));
  const text = $derived(briefing(m.description));
  const meets = $derived(meetingsOf(m));
  const known = $derived(blueprintsStore.fetchedAt != null);

  const figures = $derived([
    { label: "aUEC", value: pay ? fmt(pay) : m.payout.calculated ? "Not said" : "None" },
    { label: "Rep", value: rep ? `${rep > 0 ? "+" : ""}${fmt(rep)}` : m.reputation.length ? "Not said" : "None" },
    { label: time?.yours ? "Your time" : "Game says", value: time ? span(time.min) : "Not said" },
    { label: "aUEC a minute", value: pay && time ? perMinute(pay, time.min) : "Not known" },
  ]);

  type Pool = MissionEntryView["blueprint_rewards"][number];
  /** Pools of one blueprint are no draw: those stand in one list. */
  const pools = $derived.by(() => {
    const single = m.blueprint_rewards.filter((p) => p.blueprints.length === 1);
    const draws = m.blueprint_rewards.filter((p) => p.blueprints.length > 1).map((p) => [p]);
    return [...draws, ...(single.length ? [single] : [])].map(poolOf);
  });
  function poolOf(ps: Pool[]) {
    const percent = (n: number) => `${Math.round(n * 1000) / 10}%`;
    const list = ps.flatMap((p) => {
      const mine = p.blueprints.map((b) => known && blueprintsStore.owns(b.blueprint_record_guid));
      const lack = mine.filter((x) => !x).length;
      return p.blueprints.map((b, i) => ({ guid: b.blueprint_record_guid, name: b.name ?? "?", yours: mine[i], odds: mine[i] ? "yours" : percent(p.chance / lack) }));
    });
    const lack = list.filter((b) => !b.yours).length;
    const [{ chance }] = ps;
    return {
      run: ps.length > 1 ? "each by itself" : chance >= 1 ? "one a run" : `one in ${percent(chance)} of runs`,
      fresh: !known ? "" : lack ? `${lack} of ${list.length} new to you` : "all yours",
      list: list.sort((a, b) => Number(a.yours) - Number(b.yours)),
    };
  }

  const extras = $derived([
    ...m.scrip.map((s) => ({ name: s.name ?? "Scrip", value: fmt(s.amount) })),
    ...m.item_rewards.map((i) => ({ name: i.name ?? "Item", value: fmt(i.amount) })),
    ...m.reputation
      .filter((r) => r.faction_guid !== m.faction?.guid && r.amount != null)
      .map((r) => ({ name: factionName(r.faction_guid) ?? "Another faction", value: `${r.amount! > 0 ? "+" : ""}${fmt(r.amount!)} rep` })),
  ]);

  const takes = $derived([
    { name: "Rank", value: version.ladder ? windowText(version.ladder) : "Any rank" },
    ...m.rep_required
      .filter((r) => r.faction !== m.faction?.name || r.exclude)
      .map((r) => ({ name: r.exclude ? "Closed to" : "Also", value: `${r.faction ?? "Another faction"}, ${rangeText(r)}` })),
    { name: "Law", value: m.illegal ? "Illegal" : "Legal" },
    { name: "Sharing", value: m.shareable ? "Yes" : "No" },
    ...(m.once_only ? [{ name: "Repeats", value: "Once only" }] : m.cooldown_seconds ? [{ name: "Again after", value: span(m.cooldown_seconds / 60) }] : []),
  ]);

  const places = $derived(m.locations.reduce((n, l) => n + l.places.length, 0));
</script>

<article class="pane" aria-label={row.title}>
  {#if onback}
    <div class="back"><Button variant="ghost" onclick={onback}><ArrowLeft size={15} />Missions</Button></div>
  {/if}
  <header>
    <span class="tile" style:--hue={look.hue}><Icon size={15} /></span>
    <div>
      <h2><Slots text={row.title} /></h2>
      <p>{[row.faction, row.work].filter(Boolean).join(", ")}</p>
    </div>
    <PlanPair
      plan={version.ids.map((id) => plansStore.missionOf(id)).find(Boolean)}
      add={(parked) => addMissionPlan({ mission: version.id, title: missionTitle(m) }, parked)}
    />
  </header>
  <div class="scroll" bind:this={box}>
    {#if reason}<p class="reason">{reason}</p>{/if}
    <dl class="figures">
      {#each figures as f (f.label)}<div><dt>{f.label}</dt><dd>{f.value}</dd></div>{/each}
    </dl>

    {#if row.versions.length > 1}
      <section>
        <h3>Versions<span>{row.versions.length}</span></h3>
        <div class="versions">
          {#each row.versions as v (v.id)}
            {@const t = minutesOf(v.m, sessionStore.runMinutes)}
            {@const p = payOf(v.m)}
            <button type="button" class:on={v === version} aria-pressed={v === version} onclick={() => onversion(v.id)}>
              <span>{whereText([v]) || "Place not said"}</span>
              <span class="dim">{v.ladder ? windowText(v.ladder) : "Any rank"}</span>
              <span class="right">{p ? fmt(p) : ""}</span>
              <span class="right dim">{t ? span(t.min) : ""}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}

    {#if text}
      <section>
        <h3>Briefing</h3>
        <p class="text" class:cut={!all && text.length > LONG}><RichText {text} /></p>
        {#if text.length > LONG}<button type="button" class="link" onclick={() => (all = !all)}>{all ? "Less" : "Read all"}</button>{/if}
      </section>
    {/if}

    {#if m.chain_gates.length}
      <section>
        <h3>Missions first</h3>
        {#each m.chain_gates as g, i (i)}
          {@const p = gateProgress(g, standingStore.completed, standingStore.tags)}
          {@const points = countsPoints(g)}
          <p class="gate">
            <span>
              {g.need > 1 ? `${fmt(g.need)} ${points ? "points" : "runs"} of ${g.missions.length > 1 ? "any of these" : "this"}` : g.missions.length > 1 ? "Any one of these" : "This one"}
            </span>
            {#if standingStore.known}<span>{p.left === 0 ? "done" : g.need > 1 ? `${fmt(p.have)} done` : ""}</span>{/if}
          </p>
          <ul>
            {#each g.missions.slice(0, WAYS) as c (c.mission_id)}
              <li class:quiet={c.contracts.some((x) => standingStore.completed.has(x))}>
                <button type="button" class="link" onclick={() => onopen(c.mission_id)}>{nameOf(c.title)}</button>
                {#if points && p.left > 0}<span>{runsOf(p.left, c)} runs</span>{/if}
              </li>
            {/each}
          </ul>
          {#if g.missions.length > WAYS}
            <button type="button" class="link" onclick={() => ongate(version.id, i)}>Show all {g.missions.length}</button>
          {/if}
        {/each}
      </section>
    {/if}

    {#if m.encounters.length}
      <section>
        <h3>What you meet{#if meets.from.length}<span>{meets.from.join(", ")}</span>{/if}</h3>
        {#if meets.people.length}
          <ul class="two people">
            {#each meets.people as e (e.name)}<li><span>{e.name}</span><span>{range(e.min, e.max)}</span></li>{/each}
          </ul>
        {/if}
        {#each meets.ships as w, i (i)}
          <p class="wave">
            <span>{waves(w.waves)}</span>
            <span>{range(w.min, w.max)} {w.max === 1 ? "ship" : "ships"}{w.waves.length > 1 ? " a wave" : ""}{w.ships.length > 1 ? `, ${w.ships.length} types` : ""}</span>
            <small>{(everyShip ? w.ships : w.ships.slice(0, SHIPS)).join(", ")}{!everyShip && w.ships.length > SHIPS ? ` and ${w.ships.length - SHIPS} more` : ""}</small>
          </p>
        {/each}
        {#if meets.ships.some((w) => w.ships.length > SHIPS)}
          <button type="button" class="link" onclick={() => (everyShip = !everyShip)}>{everyShip ? "Fewer ships" : "Every ship"}</button>
        {/if}
      </section>
    {/if}

    {#each pools as p, i (i)}
      <section>
        <h3>Blueprints<span>{p.run}</span>{#if p.fresh}<span>{p.fresh}</span>{/if}</h3>
        <ul class="two">
          {#each p.list as b (b.guid)}
            <li class:quiet={b.yours} class:want={b.guid === blueprint}><span data-tip={b.name}>{b.name}</span><span>{b.odds}</span></li>
          {/each}
        </ul>
      </section>
    {/each}

    {#if extras.length}
      <section>
        <h3>Also gives</h3>
        <ul class="two">{#each extras as e, i (i)}<li><span data-tip={e.name}>{e.name}</span><span>{e.value}</span></li>{/each}</ul>
      </section>
    {/if}

    {#if m.cargo.length}
      <section>
        <h3>Cargo</h3>
        <ul class="two">
          {#each m.cargo as c, i (i)}<li><span>{c.commodity ?? "?"}</span><span>{range(c.min_scu, c.max_scu)} SCU</span></li>{/each}
        </ul>
      </section>
    {/if}

    <section>
      <h3>What it takes</h3>
      <ul class="two facts">
        {#each takes as t, i (i)}<li><span>{t.name}</span><span data-tip={t.value}>{t.value}</span></li>{/each}
      </ul>
    </section>

    {#if places}
      <section>
        <h3>Where{#if places > 1}<span>one of {places} places</span>{/if}</h3>
        {#each m.locations as l, i (i)}
          {@const names = l.places.map((p) => p.name).filter(Boolean)}
          <p class="wave">
            <span>{regionKey(l.system, l.name)}</span>
            <span>{l.places.length === 1 ? "1 place" : `${l.places.length} places`}</span>
            {#if names.length && names.length <= 8}<small>{names.join(", ")}</small>{/if}
          </p>
        {/each}
      </section>
    {/if}
  </div>
</article>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    container-type: inline-size;
    border: 1px solid var(--border);
    border-bottom: 0;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
    background: var(--card);
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .back {
    padding: 8px 8px 0;
  }
  header {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) auto;
    gap: 12px;
    padding: 16px 18px 14px;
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
  h2,
  p {
    margin: 0;
  }
  header p {
    margin-top: 2px;
    color: var(--text-dim);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 18px 28px;
  }
  .reason {
    margin-bottom: 14px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    color: var(--warning-text);
  }
  .figures {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 1px;
    margin: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--border);
  }
  .figures > div {
    min-width: 0;
    padding: 8px 12px;
    background: var(--card);
  }
  @container (max-width: 479px) {
    .figures {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  dd {
    margin: 0;
    font-size: 1.125rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  section {
    padding-top: 16px;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 12px;
    margin: 0 0 8px;
  }
  h3 span {
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  .versions {
    display: grid;
    gap: 2px;
    margin-inline: -10px;
  }
  .versions button {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 0.8fr) 76px 60px;
    gap: 0 12px;
    align-items: center;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .versions button:hover {
    background: var(--secondary);
  }
  .versions button.on {
    background: var(--accent);
  }
  .versions button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .versions span,
  li > :first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .right {
    text-align: right;
  }
  .dim,
  .text,
  .wave > span + span,
  small {
    color: var(--text-dim);
  }
  .text {
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .text.cut {
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .link {
    all: unset;
    color: var(--primary-text);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .link:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .gate,
  .wave {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 12px;
  }
  .gate {
    color: var(--text-dim);
  }
  .wave + .wave,
  .people + .wave,
  ul + .gate,
  .link + .gate {
    margin-top: 8px;
  }
  .gate + ul {
    margin: 4px 0;
  }
  .wave small {
    grid-column: 1 / -1;
    font-size: 0.75rem;
  }
  ul {
    display: grid;
    gap: 4px 24px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .two {
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    min-width: 0;
  }
  li > span + span,
  li > button + span {
    flex: none;
    color: var(--text-dim);
  }
  .facts li > :first-child {
    flex: none;
    color: var(--text-dim);
  }
  .facts li > :last-child {
    flex: 0 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .quiet,
  .quiet > :global(*) {
    color: var(--text-faint);
  }
  .want {
    font-weight: 500;
    color: var(--text-strong);
  }
</style>
