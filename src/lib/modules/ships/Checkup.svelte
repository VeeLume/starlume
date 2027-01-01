<script lang="ts">
  // The check-up of the open ship: for what one does with it and the parts one
  // can get, what to change first, what is worth a thought and what is fine.
  // Rules: ./model/checkup; the figures are worked out on the ship itself.
  import type { Snippet } from "svelte";
  import { Crosshair, Fan, Gauge, Hammer, HeartPulse, ListChecks, PackageCheck, Shield, Sparkles, Store, Swords, Target, Truck, User, VenetianMask, Zap } from "lucide-svelte";
  import type { CandidateView, FleetShipView, ShipRowView } from "$lib/bindings";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import { checkup, dropCheckup, loadAfter, loadCheckup, shipsCheckup } from "$lib/state/checkup.svelte";
  import { shipsUi } from "$lib/state/ships.svelte";
  import CheckPane from "./CheckPane.svelte";
  import type { BuildBrowse } from "./browse";
  import { count } from "./model/offer";
  import { PURPOSES, type Advice, type FromId, type KindId, type Level, type PurposeId } from "./model/checkup";
  import type { Fleet } from "./model/fleet";
  import type { RatePart } from "./model/partRating";

  let {
    channel,
    ship,
    fleet,
    rate,
    blueprints,
    browse,
    onfit,
    onmore,
    onplan,
  }: {
    channel: string;
    ship: ShipRowView;
    fleet: Fleet;
    rate: RatePart;
    /** What your blueprints make, "type name". */
    blueprints: ReadonlySet<string>;
    /** The page's address: `kind` is the purpose, `sel` the picked swap. */
    browse: BuildBrowse;
    onfit: (swaps: Advice[]) => void;
    /** Show every part that fits these ports. */
    onmore: (ports: string[][]) => void;
    /** Plans is on: put these parts there; false when it did not work. */
    onplan: ((swaps: Advice[]) => Promise<boolean>) | null;
  } = $props();

  const LOOK: Record<KindId, { icon: typeof Shield; hue: string }> = {
    pilot: { icon: Crosshair, hue: "var(--hue-apricot)" },
    turrets: { icon: Target, hue: "var(--hue-rose)" },
    shields: { icon: Shield, hue: "var(--hue-sky)" },
    power: { icon: Zap, hue: "var(--primary)" },
    coolers: { icon: Fan, hue: "var(--hue-teal)" },
    quantum: { icon: Sparkles, hue: "var(--primary)" },
  };
  const ICONS: Record<PurposeId, typeof Shield> = { all: ListChecks, fighting: Swords, hauling: Truck, stealth: VenetianMask, travel: Gauge };
  const FROM: { id: FromId; label: string; icon: typeof Shield; hue: string }[] = [
    { id: "shops", label: "Shops", icon: Store, hue: "var(--hue-sand)" },
    { id: "held", label: "What you hold", icon: PackageCheck, hue: "var(--hue-teal)" },
    { id: "craft", label: "Your blueprints", icon: Hammer, hue: "var(--hue-apricot)" },
    { id: "players", label: "Other players", icon: User, hue: "var(--hue-sky)" },
  ];
  const LEVELS: { id: Level; label: string; n: string }[] = [
    { id: "first", label: "Change first", n: "to change first" },
    { id: "optional", label: "Optional", n: "optional" },
    { id: "good", label: "Good", n: "good" },
  ];

  const purpose = $derived(PURPOSES.find((p) => p.id === browse.values.kind) ?? PURPOSES[0]);
  const craftable = (c: CandidateView) => blueprints.has(`${c.itemType} ${c.name}`);
  $effect(() => {
    // Again when the ship, its parts or its power change.
    void JSON.stringify([shipsUi.edits[shipsUi.ship], shipsUi.off[shipsUi.ship], shipsUi.levels[shipsUi.ship], checkup.from]);
    void loadCheckup(channel, purpose.id, fleet.hulls as FleetShipView[], craftable, blueprints.size);
  });
  $effect(() => dropCheckup);

  const advice = $derived(shipsCheckup.advice ?? []);
  const groups = $derived(LEVELS.map((l) => ({ ...l, list: advice.filter((a) => a.level === l.id) })).filter((g) => g.list.length));
  const open = $derived(advice.filter((a) => a.to));
  const first = $derived(advice.filter((a) => a.level === "first"));
  const chosen = $derived(open.find((a) => a.topic.key === browse.values.sel) ?? null);
  /** Beside the list: the picked swap, else all that come first. */
  const swaps = $derived(chosen ? [chosen] : first.length ? first : open.slice(0, 1));
  $effect(() => {
    if (swaps.length) void loadAfter(channel, swaps);
  });
  const pick = (key: string) => browse.set("sel", browse.values.sel === key ? "" : key);
  const wide = (v: number, a: Advice) => `${(Math.max(v, 0) / Math.max(a.now ?? 0, a.to?.value ?? 0, 1e-9)) * 100}%`;
  const points = (a: Advice, c: { itemType: string | null; size: number; stats: CandidateView["stats"] } | null) => (c && a.judged.rating !== null ? (rate(c.itemType, c.size, c.stats)[a.judged.rating] ?? null) : null);
  function toggle(id: FromId) {
    checkup.from = checkup.from.includes(id) ? checkup.from.filter((f) => f !== id) : [...checkup.from, id];
  }
  let beside = $state(true);
</script>

{#snippet rail(close: () => void)}
  <div class="rail">
    <h3>Used for</h3>
    {#each PURPOSES as p (p.id)}
      <RailEntry icon={ICONS[p.id]} hue="var(--primary)" name={p.label} on={purpose.id === p.id} onclick={() => (close(), browse.setMany({ kind: p.id === "all" ? "" : p.id, sel: "" }))} />
    {/each}
    <h3>Parts from</h3>
    {#each FROM as f (f.id)}
      <RailEntry icon={f.icon} hue={f.hue} name={f.label} on={checkup.from.includes(f.id)} onclick={() => toggle(f.id)} />
    {/each}
  </div>
{/snippet}

{#snippet chip(a: Advice, c: Parameters<typeof points>[1])}
  {@const r = points(a, c)}
  {#if r}<span class="rt" style:--on="{r.strength * 100}%" data-tip={r.tip}>{r.points ?? "–"}</span>{/if}
{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <div class="title">
    {#if menu}{@render menu()}{/if}
    <span class="sign"><HeartPulse size={24} /></span>
    <h2>Check-up</h2>
    {#each LEVELS as l (l.id)}<span class="n"><b>{advice.filter((a) => a.level === l.id).length}</b>{l.n}</span>{/each}
  </div>
{/snippet}

{#snippet list()}
  <div class="list">
    {#each groups as g (g.id)}
      <h3 class={g.id}>{g.label}</h3>
      {#each g.list as a (a.topic.key)}
        {@const look = LOOK[a.topic.kind]}
        {@const Icon = look.icon}
        {#if a.to}
          <button type="button" class="row" class:on={swaps.includes(a)} style:--hue={look.hue} onclick={() => pick(a.topic.key)}>
            <span class="icon"><Icon size={20} /></span>
            <span class="what"><b>{a.topic.label}</b><small>{a.topic.ports.length} of size {a.topic.size}</small></span>
            <span class="what part"><b data-tip={a.to.part.name}>{a.topic.ports.length > 1 ? `${a.topic.ports.length}× ` : ""}{a.to.part.name}</b><small data-tip={a.topic.names.join(", ")}>for {a.topic.names[0] || "an empty slot"}{a.topic.names.length > 1 ? ` and ${a.topic.names.length - 1} more` : ""}</small></span>
            {#if a.hurts}<span class="hurts" data-tip="How many of the {fleet.count} ships their shots can damage"><span><em>{a.hurts.now}</em><b>{a.hurts.to}</b></span><small>ships damaged</small></span>{:else}<span class="rates">{@render chip(a, a.topic.from)}{@render chip(a, a.to.part)}</span>{/if}
            <span class="bars">
              <i><u class="old" style:width={wide(a.now ?? 0, a)}></u></i><em>{a.now === null ? "–" : a.judged.fmt(a.now)}</em>
              <i><u style:width={wide(a.to.value, a)}></u></i><b>{a.judged.fmt(a.to.value)}</b>
              <small>{a.judged.unit}</small>
            </span>
            <span class="cost"><b>{a.to.got.cost === null ? (a.to.got.from === "held" ? "You hold it" : "Craft it") : count(a.to.got.cost)}</b><small data-tip={a.to.got.place}>{a.to.got.place}</small></span>
          </button>
        {:else}
          <div class="row fine" style:--hue={look.hue}>
            <span class="icon"><Icon size={20} /></span>
            <span class="what"><b>{a.topic.label}</b><small>{a.topic.ports.length} of size {a.topic.size}</small></span>
            <span class="what part"><b>{a.topic.names[0]}</b>{#if a.topic.names.length > 1}<small>and {a.topic.names.slice(1).join(", ")}</small>{/if}</span>
            {#if a.hurts}<span class="hurts"><b>{a.hurts.now}</b><small>ships damaged</small></span>{:else}<span class="rates">{@render chip(a, a.topic.from)}</span>{/if}
            <span class="fact"><b>{a.now === null ? "–" : a.judged.fmt(a.now)}</b><small>{a.judged.unit}</small></span>
            <button type="button" class="more" onclick={() => onmore(a.topic.ports)}>Other parts</button>
          </div>
        {/if}
      {/each}
    {/each}
    {#if shipsCheckup.error}<p class="error">{shipsCheckup.error}</p>
    {:else if !shipsCheckup.advice}<p class="hint">Trying the parts on your ship…</p>
    {:else if !checkup.from.length}<p class="hint">Pick where parts may come from to see what to change.</p>
    {:else if !advice.length}<p class="hint">This ship has no parts to change.</p>{/if}
  </div>
{/snippet}

{#snippet pane()}
  {#if swaps.length && shipsCheckup.page}
    <CheckPane
      {swaps}
      title={chosen ? chosen.topic.label : first.length ? "Change first" : swaps[0].topic.label}
      hue={swaps.length === 1 ? LOOK[swaps[0].topic.kind].hue : "var(--primary)"}
      icon={swaps.length === 1 ? LOOK[swaps[0].topic.kind].icon : HeartPulse}
      {ship}
      {fleet}
      before={shipsCheckup.page}
      after={shipsCheckup.after}
      {onfit}
      {onmore}
      {onplan}
      back={beside ? undefined : { label: "Check-up", press: () => browse.set("sel", "") }}
    />
  {:else}<div class="empty">{#if shipsCheckup.advice}Nothing to change for {purpose.label.toLowerCase()} use.{/if}</div>{/if}
{/snippet}

<div class="checkup">
  <BrowseColumns --browse-pane="clamp(400px, 29.5%, 500px)" --browse-rail-width="236px" bind:beside {rail} railLabel="Used for and parts from" heading={purpose.label} listLabel="Check-up" {head} {list} {pane} picked={!!chosen} onback={() => browse.set("sel", "")} />
</div>

<style>
  .checkup {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .rail {
    display: flex;
    flex-direction: column;
    gap: 2px;
    height: 100%;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .rail h3 {
    margin: 2px 10px 6px;
    font-size: 0.75rem;
    font-weight: 500;
    color: var(--text-dim);
  }
  .rail :global(button + h3) {
    margin-top: 18px;
  }
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 18px;
    padding-bottom: 4px;
  }
  .sign,
  .icon {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 7px;
    background: color-mix(in oklab, var(--hue, var(--primary)) 18%, var(--background));
    color: color-mix(in oklab, var(--hue, var(--primary)) 70%, var(--foreground));
  }
  h2 {
    margin: 0 8px 0 -4px;
    font: 700 1.5rem / 1.2 var(--font-display);
    color: color-mix(in oklab, var(--primary) 62%, var(--foreground));
  }
  .n {
    display: flex;
    align-items: baseline;
    gap: 7px;
    font-size: 0.875rem;
    color: var(--text-dim);
  }
  .n b {
    font-size: 1.0625rem;
    color: var(--text-strong);
    font-variant-numeric: tabular-nums;
  }
  .list {
    container-type: inline-size;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
    font-variant-numeric: tabular-nums;
  }
  .list h3 {
    margin: 16px 0 6px;
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .list h3.first {
    color: var(--warning-text);
  }
  .list h3.good {
    color: var(--success-text);
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 42px minmax(7.5rem, 0.8fr) minmax(0, 1.5fr) 5.5rem minmax(9rem, 1fr) 7.5rem;
    gap: 0 16px;
    align-items: center;
    width: 100%;
    min-height: 64px;
    padding: 6px 12px 6px 8px;
    border-radius: var(--radius);
    font-size: 0.875rem;
  }
  button.row {
    cursor: pointer;
  }
  button.row:hover {
    background: var(--secondary);
  }
  button.row.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  button.row:focus-visible,
  .more:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .fine {
    min-height: 54px;
  }
  .what,
  .cost,
  .fact {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .what > *,
  .cost > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .cost {
    text-align: right;
  }
  .rates {
    display: flex;
    gap: 6px;
  }
  .hurts {
    display: grid;
    gap: 2px;
    white-space: nowrap;
  }
  .hurts > span {
    display: flex;
    gap: 10px;
  }
  .hurts em {
    font-style: normal;
    color: var(--text-dim);
  }
  .rt {
    display: grid;
    place-items: center;
    width: 32px;
    height: 26px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
    font-weight: 700;
    color: var(--foreground);
  }
  .bars {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 10px;
    align-items: center;
  }
  .bars em {
    font-style: normal;
    text-align: right;
    color: var(--text-dim);
  }
  .bars b {
    text-align: right;
  }
  .bars i {
    height: 5px;
    border-radius: 3px;
    background: color-mix(in oklab, var(--foreground) 10%, transparent);
  }
  .bars u {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .bars u.old {
    background: color-mix(in oklab, var(--foreground) 34%, transparent);
  }
  .more {
    all: unset;
    justify-self: end;
    font-size: 0.8125rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .more:hover {
    text-decoration: underline;
  }
  .hint,
  .empty {
    padding: 16px 8px;
    color: var(--text-dim);
  }
  .error {
    color: var(--destructive-text);
  }
  /* Narrow: what is on its size goes, then the ratings. */
  @container (max-width: 760px) {
    .row {
      grid-template-columns: 42px minmax(0, 1.4fr) minmax(8rem, 1fr) 6.5rem;
    }
    .row > .what:not(.part),
    .hurts,
    .rates {
      display: none;
    }
  }
</style>
