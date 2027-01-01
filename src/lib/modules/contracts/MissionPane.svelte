<script lang="ts">
  // One mission beside the list, in two ways of showing a thing: four figures
  // (what a run gives and takes), then sections built the same, a name with its
  // sum over lines of a mark, a name and a value (`PaneLine`).
  import { Ban, Check, Circle, Gift, Hammer, MapPin, Medal, Repeat, Scale, ShieldHalf, Swords, Timer, User, Users } from "lucide-svelte";
  import type { BlueprintRowView, MissionEntryView } from "$lib/bindings";
  import { lookOf as itemLookOf } from "$lib/catalog/look";
  import { shelfOf } from "$lib/catalog/model";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import PaneLine from "$lib/components/browse/PaneLine.svelte";
  import RichText from "$lib/components/catalog/RichText.svelte";
  import { blueprintsStore } from "$lib/state/blueprints.svelte";
  import { addMissionPlan, plansStore } from "$lib/state/plans.svelte";
  import { sessionStore } from "$lib/state/session.svelte";
  import { standingStore } from "$lib/state/standing.svelte";
  import { lookOf } from "./look";
  import {
    briefing,
    briefingStart,
    cargoOf,
    countsPoints,
    gateProgress,
    meetingsOf,
    minutesOf,
    missionTitle,
    namesRanks,
    nameOf,
    ownRep,
    payOf,
    rangeOf,
    rangeText,
    reasonOf,
    regionKey,
    runsOf,
    span,
    whereText,
    windowText,
    type FactionEntry,
    type MissionRow,
    type MissionVersion,
    type You,
  } from "./model";
  import RankSteps from "./RankSteps.svelte";
  import Slots from "./Slots.svelte";
  import Waves from "./Waves.svelte";

  let {
    row,
    version,
    you,
    faction = undefined,
    factionName,
    recipes,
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
    /** Who gives it, where the list's head does not say your rank already. */
    faction?: FactionEntry;
    /** A faction's name by its record. */
    factionName: (guid: string | null) => string | undefined;
    /** What each blueprint makes; empty until that is read. */
    recipes: Map<string, BlueprintRowView>;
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
  const LONG = 200;
  /** So many lines of a long list stand there at first. */
  const LINES = 5;
  const WAYS = 4;
  let all = $state(false);
  let open = $state({ blueprints: false, places: false, versions: false });
  // Another mission begins cut again; another version of the same one stays as
  // it is.
  $effect.pre(() => {
    void row.key;
    all = false;
    open = { blueprints: false, places: false, versions: false };
  });

  const fmt = (n: number) => n.toLocaleString("en-US");
  const perMinute = (n: number, min: number) => (n / min >= 100 ? fmt(Math.round(n / min)) : (n / min).toFixed(1));
  const percent = (n: number) => `${Math.round(n * 1000) / 10}%`;
  const UNKNOWN = "–";

  const m = $derived(version.m);
  const look = $derived(lookOf(row.work));
  const reason = $derived(row.event ? "Only offered while its event runs" : you ? reasonOf(row, version, you) : "");
  const time = $derived(minutesOf(m, sessionStore.runMinutes));
  const pay = $derived(payOf(m));
  const rep = $derived(ownRep(m));
  const text = $derived(briefing(m.description));
  const meets = $derived(meetingsOf(m));
  const cargo = $derived(cargoOf(m));
  const known = $derived(blueprintsStore.fetchedAt != null);

  const figures = $derived([
    { label: "aUEC", value: pay ? fmt(pay) : m.payout.calculated ? UNKNOWN : "0" },
    { label: "rep", value: rep ? `${rep > 0 ? "+" : ""}${fmt(rep)}` : m.reputation.length ? UNKNOWN : "0" },
    { label: time?.yours ? "your time" : "game says", value: time ? span(time.min) : UNKNOWN },
    { label: "aUEC a minute", value: pay && time ? perMinute(pay, time.min) : UNKNOWN },
  ]);

  // ── Versions: places, ranks, pays ─────────────────────────────────────────
  /** The versions differ by rank too, not only by place. */
  const ranksDiffer = $derived(new Set(row.versions.map((v) => (v.ladder ? windowText(v.ladder) : ""))).size > 1);
  const placed = $derived(row.versions.some((v) => whereText([v])));
  const versions = $derived(
    row.versions.map((v, i) => ({
      id: v.id,
      on: v === version,
      name: [whereText([v]) || (placed ? "Place not said" : `Version ${i + 1}`), ...(ranksDiffer ? [v.ladder ? windowText(v.ladder) : "Any rank"] : [])].join(", "),
      value: payOf(v.m) ? fmt(payOf(v.m)!) : UNKNOWN,
    })),
  );

  // ── Blueprints ────────────────────────────────────────────────────────────
  const blueprints = $derived.by(() => {
    const by = new Map<string, { guid: string; name: string; yours: boolean; odds: number }>();
    for (const p of m.blueprint_rewards) {
      const lack = p.blueprints.filter((b) => !(known && blueprintsStore.owns(b.blueprint_record_guid))).length;
      for (const b of p.blueprints) {
        const guid = b.blueprint_record_guid;
        const yours = known && blueprintsStore.owns(guid);
        const odds = yours ? 0 : p.chance / lack;
        const had = by.get(guid);
        // In several pools, each of them may give it.
        by.set(guid, { guid, name: b.name ?? "?", yours, odds: had ? 1 - (1 - had.odds) * (1 - odds) : odds });
      }
    }
    return [...by.values()].sort((a, b) => Number(b.guid === blueprint) - Number(a.guid === blueprint) || Number(a.yours) - Number(b.yours) || b.odds - a.odds);
  });
  const fresh = $derived(blueprints.filter((b) => !b.yours).length);
  const recipeLook = (guid: string) => {
    const r = recipes.get(guid);
    return r ? itemLookOf(shelfOf(r.itemType).name) : { icon: Hammer, hue: look.hue };
  };
  /** What one run draws. */
  const draw = $derived.by(() => {
    const draws = m.blueprint_rewards.filter((p) => p.blueprints.length > 1);
    if (!draws.length || !fresh) return "";
    if (m.blueprint_rewards.length > 1) return `one from each of ${m.blueprint_rewards.length} sets`;
    return draws[0].chance >= 1 ? "one of them" : `one, in ${percent(draws[0].chance)} of runs`;
  });

  const extras = $derived([
    ...m.scrip.map((s) => ({ name: s.name ?? "Scrip", value: fmt(s.amount) })),
    ...m.item_rewards.map((i) => ({ name: i.name ?? "Item", value: fmt(i.amount) })),
    ...m.reputation
      .filter((r) => r.faction_guid !== m.faction?.guid && r.amount != null)
      .map((r) => ({ name: factionName(r.faction_guid) ?? "Another faction", value: `${r.amount! > 0 ? "+" : ""}${fmt(r.amount!)} rep` })),
  ]);

  const takes = $derived([
    { icon: Medal, name: "Rank", value: version.ladder ? windowText(version.ladder) : "Any rank" },
    ...m.rep_required
      .filter((r) => r.faction !== m.faction?.name || r.exclude)
      .map((r) => ({ icon: r.exclude ? Ban : Medal, name: `${r.exclude ? "Closed to" : "Also"} ${r.faction ?? "another faction"}`, value: rangeText(r) })),
    { icon: Scale, name: "Law", value: m.illegal ? "Illegal" : "Legal" },
    { icon: Users, name: "Sharing", value: m.shareable ? "Yes" : "No" },
    ...(m.once_only ? [{ icon: Repeat, name: "Repeats", value: "Once only" }] : m.cooldown_seconds ? [{ icon: Timer, name: "Again after", value: span(m.cooldown_seconds / 60) }] : []),
  ]);

  // ── Places ────────────────────────────────────────────────────────────────
  const placeCount = $derived(m.locations.reduce((n, l) => n + l.places.length, 0));
  /** Named where the game names a handful, else counted by region. */
  const places = $derived(
    m.locations.flatMap((l) => {
      const region = regionKey(l.system, l.name);
      const names = l.places.map((p) => p.name).filter((n): n is string => !!n);
      return names.length && names.length <= 8
        ? names.map((name) => ({ name, value: name === region ? "" : region }))
        : [{ name: region, value: l.places.length === 1 ? "1 place" : `${l.places.length} places` }];
    }),
  );

  const next = $derived(faction?.ladder && faction.score != null && faction.you >= 0 && faction.you + 1 < faction.ladder.ranks.length ? faction.you + 1 : -1);
  const showsRank = $derived(!!faction?.ladder && faction.score != null && namesRanks(faction.ladder) && faction.ladder.ranks.length <= 9);
</script>

{#snippet title()}<Slots text={row.title} />{/snippet}

{#snippet sub()}
  <span class="sub">{#each [row.faction, whereText([version]), row.faction ? "" : row.work].filter(Boolean) as s, i (i)}<span>{s}</span>{/each}</span>
{/snippet}

{#snippet actions()}
  <PlanPair
    plan={version.ids.map((id) => plansStore.missionOf(id)).find(Boolean)}
    add={(parked) => addMissionPlan({ mission: version.id, title: missionTitle(m) }, parked)}
  />
{/snippet}

{#snippet more(key: keyof typeof open, n: number)}
  {#if n > LINES}<button type="button" class="link" onclick={() => (open[key] = !open[key])}>{open[key] ? "Show fewer" : `Show ${n - LINES} more`}</button>{/if}
{/snippet}

<DetailPane
  label={row.title}
  {title}
  {sub}
  icon={look.icon}
  hue={look.hue}
  {actions}
  {figures}
  note={reason}
  of={row.key}
  back={onback && { label: "Missions", press: onback }}
>
  {#if text}
    <section>
      <h3>Briefing</h3>
      <p class="text" class:cut={!all && text.length > LONG}><RichText text={!all && text.length > LONG ? briefingStart(text) : text} /></p>
      {#if text.length > LONG}<button type="button" class="link" onclick={() => (all = !all)}>{all ? "Less" : "Read all"}</button>{/if}
    </section>
  {/if}

  {#each m.chain_gates as g, i (i)}
    {@const p = gateProgress(g, standingStore.completed, standingStore.tags)}
    {@const points = countsPoints(g)}
    {@const shut = standingStore.known && p.left > 0}
    <section>
      <h3>
        {i ? "And then" : "Missions first"}
        <span>
          {#if g.need > 1}
            {standingStore.known ? `${fmt(Math.min(p.have, g.need))} of ` : ""}{fmt(g.need)} {points ? "points" : "runs"}
          {:else if g.missions.length > 1}any one of these{/if}
        </span>
      </h3>
      {#each g.missions.slice(0, WAYS) as c (c.mission_id)}
        {@const done = c.contracts.some((x) => standingStore.completed.has(x)) || (standingStore.known && !shut && g.missions.length === 1)}
        <PaneLine
          icon={done ? Check : Circle}
          name={nameOf(c.title)}
          value={done ? "Done" : points && shut ? `${fmt(runsOf(p.left, c))} ${runsOf(p.left, c) === 1 ? "run" : "runs"}` : ""}
          tone={done ? "good" : ""}
          onclick={() => onopen(c.mission_id)}
        />
      {/each}
      {#if g.missions.length > WAYS}<button type="button" class="link" onclick={() => ongate(version.id, i)}>Show all {g.missions.length}</button>{/if}
    </section>
  {/each}

  {#if cargo.goods.length}
    <section>
      <h3>Cargo<span>{rangeOf(cargo)} SCU</span></h3>
      {#if cargo.goods.length > 1}
        <div class="stack" aria-hidden="true">{#each cargo.goods as g, i (g.name)}<i class="pane-shade" style:--shade={i} style:flex-grow={g.max}></i>{/each}</div>
      {/if}
      {#each cargo.goods as g, i (g.name)}<PaneLine shade={i} name={g.name} value="{rangeOf(g)} SCU" />{/each}
    </section>
  {/if}

  {#if meets.waves.length || meets.friends.length}
    <section>
      <h3>Ships{#if meets.waves.length}<span>{rangeOf(meets.ships)}{meets.waves.length > 1 ? ` in ${meets.waves.length} waves` : ""}</span>{/if}</h3>
      {#if meets.waves.length}<Waves waves={meets.waves} of={version.id} />{/if}
      {#each meets.friends as f, i (i)}<PaneLine icon={ShieldHalf} name={f.name} value="{rangeOf(f)} {f.what}" />{/each}
      {#if !meets.people.length && meets.from.length}<PaneLine icon={Swords} name="Sent by" value={meets.from.join(", ")} />{/if}
    </section>
  {/if}

  {#if meets.people.length}
    <section>
      <h3>On foot<span>{rangeOf(meets.onFoot)}</span></h3>
      {#each meets.people as e (e.name)}<PaneLine icon={User} name={e.name} value={rangeOf(e)} />{/each}
      {#if meets.from.length}<PaneLine icon={Swords} name="Sent by" value={meets.from.join(", ")} />{/if}
    </section>
  {/if}

  {#if blueprints.length}
    <section>
      <h3>Blueprints<span>{!known ? blueprints.length : fresh ? `${fresh} of ${blueprints.length} new to you` : "All yours"}</span></h3>
      {#if draw}<PaneLine icon={Hammer} name="A run gives" value={draw} />{/if}
      {#each open.blueprints ? blueprints : blueprints.slice(0, LINES) as b (b.guid)}
        {@const l = recipeLook(b.guid)}
        <PaneLine icon={l.icon} hue={l.hue} name={b.name} value={b.yours ? "yours" : percent(b.odds)} quiet={b.yours} />
      {/each}
      {@render more("blueprints", blueprints.length)}
    </section>
  {/if}

  {#if extras.length}
    <section>
      <h3>Also gives</h3>
      {#each extras as e, i (i)}<PaneLine icon={Gift} name={e.name} value={e.value} />{/each}
    </section>
  {/if}

  {#if versions.length > 1}
    <section>
      <h3>{placed ? "Pay by place" : "Pay by version"}</h3>
      {#each versions as v, i (v.id)}
        {#if open.versions || i < LINES || v.on}<PaneLine icon={MapPin} name={v.name} value={v.value} on={v.on} onclick={() => onversion(v.id)} />{/if}
      {/each}
      {@render more("versions", versions.length)}
    </section>
  {/if}

  {#if placeCount}
    <section>
      <h3>Where{#if placeCount > 1}<span>one of {placeCount} places</span>{/if}</h3>
      {#each open.places ? places : places.slice(0, LINES) as p, i (i)}<PaneLine icon={MapPin} name={p.name} value={p.value} />{/each}
      {@render more("places", places.length)}
    </section>
  {/if}

  {#if faction?.ladder && showsRank}
    <section>
      <h3>Your rank<span>{faction.ladder.ranks[faction.you] ?? "None"}</span></h3>
      <RankSteps {faction} large />
      {#if next >= 0}<PaneLine icon={Medal} name="To {faction.ladder.ranks[next]}" value="{fmt(Math.max(0, faction.ladder.reps[next] - faction.score!))} rep" />{/if}
    </section>
  {/if}

  <section>
    <h3>Conditions</h3>
    {#each takes as t, i (i)}<PaneLine icon={t.icon} name={t.name} value={t.value} />{/each}
  </section>
</DetailPane>

<style>
  .sub {
    display: flex;
    flex-wrap: wrap;
    gap: 0 16px;
  }
  .text {
    margin: 0;
    line-height: 1.5;
    overflow-wrap: anywhere;
    color: color-mix(in oklab, var(--foreground) 82%, var(--background));
  }
  .text.cut {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .stack {
    display: flex;
    gap: 2px;
    height: 14px;
    margin: 2px 0 8px;
    border-radius: 4px;
    overflow: hidden;
  }
  .stack i {
    flex: 0 0 0;
    min-width: 2px;
  }
</style>
