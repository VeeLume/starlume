<script lang="ts">
  // The timeframe's side of the Session Log: five figures that each open
  // their own chart, what stands out, and where the money and the time went.
  // Reads the history list and its digests, never a timeline.
  import RichText from "$lib/components/catalog/RichText.svelte";
  import type { MoneyCause, SessionSummary } from "$lib/bindings";
  import { commands } from "$lib/bindings";
  import { loadShips, sessionStore } from "$lib/state/session.svelte";
  import { amount, count, dayTime, duration, signed } from "./model";
  import StretchChart, { type Measure } from "./StretchChart.svelte";
  import { byPay, compact, hours, perHour, played, standouts, type Stretch, type Totals } from "./stretch";

  let {
    stretch,
    channel,
    measure,
    now,
    hrefOf,
    onmeasure,
    onday,
  }: {
    stretch: Stretch;
    channel: string | null;
    measure: Measure;
    now: number;
    /** The link that opens a session. */
    hrefOf: (id: string) => string;
    onmeasure: (m: Measure) => void;
    onday: (from: number) => void;
  } = $props();

  const LISTED = 6;

  const t = $derived(stretch.totals);
  const top = $derived(standouts(stretch, now));
  const contracts = $derived(byPay(stretch.contracts).slice(0, LISTED));
  const ships = $derived(stretch.ships.filter((s) => s.ms >= 60_000).slice(0, LISTED));

  $effect(() => {
    const classes = ships.map((s) => s.className);
    if (classes.length) void loadShips(channel, classes);
  });
  const shipName = (cls: string) => sessionStore.ship(cls)?.name ?? names[cls] ?? "…";

  // What no ship list knows and what the log gave no title for: cleaned
  // names, from the same command the session view asks.
  let names = $state<Record<string, string>>({});
  $effect(() => {
    const unknownShips = ships.map((s) => s.className).filter((c) => sessionStore.ship(c) === null);
    const listed = top.contract ? [...contracts, top.contract] : contracts;
    const untitled = listed.flatMap((c) => (!c.title && c.contract ? [c.contract] : []));
    const rest = [...unknownShips, ...untitled].filter((n) => !(n in names));
    if (rest.length === 0) return;
    void commands
      .sessionNames({
        channel,
        places: [],
        areas: [],
        shops: [],
        vehicles: unknownShips,
        items: [],
        resources: [],
        contracts: untitled,
        destinations: [],
        item_classes: [],
      })
      .then((book) => {
        const got: Record<string, string> = {};
        for (const c of unknownShips) got[c] = book.vehicles[c]?.name ?? c;
        for (const c of untitled) got[c] = book.contracts[c]?.name ?? c;
        names = { ...names, ...got };
      });
  });
  const titleOf = (c: { title: string | null; contract: string | null }) =>
    c.title ?? (c.contract ? (names[c.contract] ?? "…") : "Untitled contract");

  interface Tile {
    id: Measure;
    label: string;
    value: string;
    /** One fact under it. */
    under: string;
    /** Against the same time before; `null` = nothing to compare with. */
    change: { text: string; up: boolean } | null;
  }
  function change(of: (t: Totals) => number | null, text: (n: number) => string): Tile["change"] {
    const a = of(t);
    const b = stretch.before && of(stretch.before);
    if (a === null || b === null || a === b) return null;
    return { text: text(Math.abs(a - b)), up: a > b };
  }
  const hourly = $derived(perHour(t));
  const latest = $derived(stretch.balance.at(-1)?.value ?? null);
  const unfinished = $derived(t.failed + t.abandoned);
  const tiles = $derived<Tile[]>([
    {
      id: "balance",
      label: "Balance",
      value: latest === null ? "–" : compact(latest),
      under: latest === null ? "not read" : signed(stretch.risen ?? 0),
      change: null,
    },
    {
      id: "played",
      label: "Played",
      value: hours(t.played),
      under: `${t.sessions} ${t.sessions === 1 ? "session" : "sessions"}`,
      change: change((x) => x.played, hours),
    },
    {
      id: "missions",
      label: "Missions",
      value: amount(t.missions),
      under: unfinished > 0 ? `${unfinished} not finished` : "all finished",
      change: change((x) => x.missions, amount),
    },
    {
      id: "hourly",
      label: "Per hour",
      value: hourly === null ? "–" : compact(hourly),
      under: `${compact(t.earned)} earned`,
      change: change(perHour, compact),
    },
    {
      id: "fights",
      label: "Destroyed",
      value: amount(t.destroyed),
      under: `${t.lost} lost, ${t.deaths} ${t.deaths === 1 ? "death" : "deaths"}`,
      change: change((x) => x.destroyed, amount),
    },
  ]);

  const CAUSE: Record<MoneyCause, string> = {
    missions: "Missions",
    trade: "Trading",
    shops: "Shops",
    ships: "Ship claims and delivery",
    other: "Other",
    untracked: "Not explained by the log",
  };
  const flows = $derived(stretch.flows.filter((f) => f.net !== 0));
  const widest = $derived(Math.max(1, ...flows.map((f) => Math.abs(f.net))));
  const longest = $derived(Math.max(1, ...ships.map((s) => s.ms)));
  const paidBest = $derived(Math.max(1, ...contracts.map((c) => c.perMinute)));

  const when = (s: SessionSummary) => dayTime(s.started_at);
  const minutes = (m: number) => (m < 1 ? "<1 min" : `${m < 10 ? Math.round(m * 10) / 10 : Math.round(m)} min`);
</script>

<div class="ov">
  <section class="main">
    <div class="tiles" role="group" aria-label="What the chart shows">
      {#each tiles as tile (tile.id)}
        <button
          type="button"
          class="tile m-{tile.id}"
          class:on={measure === tile.id}
          aria-pressed={measure === tile.id}
          onclick={() => onmeasure(tile.id)}
        >
          <span class="lab">{tile.label}</span>
          <span class="fig">{tile.value}</span>
          <span class="under">
            <span>{tile.under}</span>
            {#if tile.change}
              <span class="change" data-tip="Against the same time before">
                {tile.change.up ? "▲" : "▼"} {tile.change.text}
              </span>
            {/if}
          </span>
        </button>
      {/each}
    </div>
    <div class="body">
      <StretchChart {stretch} {measure} onpick={onday} />
    </div>
  </section>

  {#if t.sessions > 0}
    <div class="stand">
      {#if top.ship}
        {@const ship = sessionStore.ship(top.ship.className)}
        <article class="card pic" style:--hue="var(--hue-teal)">
          {#if ship?.picture}<img src={ship.picture} alt="" />{/if}
          <p class="label">Most flown</p>
          <b>{shipName(top.ship.className)}</b>
          <span class="sub">{hours(top.ship.ms)}</span>
        </article>
      {/if}
      {#if top.contract}
        <article class="card" style:--hue="var(--hue-rose)">
          <p class="label">Paid the most</p>
          <b><RichText text={titleOf(top.contract)} /></b>
          <span class="sub">
            <em>{compact(top.contract.paid)}</em> over {count(top.contract.completed, "run")}
          </span>
        </article>
      {/if}
      {#if top.best}
        <a class="card" style:--hue="var(--hue-sand)" href={hrefOf(top.best.id)}>
          <p class="label">Best session</p>
          <b class="mono">{signed(top.best.net)}</b>
          <span class="sub">{when(top.best)}</span>
        </a>
      {/if}
      {#if top.longest}
        <a class="card" style:--hue="var(--hue-sky)" href={hrefOf(top.longest.id)}>
          <p class="label">Longest session</p>
          <b class="mono">{duration(played(top.longest, now))}</b>
          <span class="sub">{when(top.longest)}</span>
        </a>
      {/if}
    </div>

    <div class="split">
      {#if contracts.length > 0}
        <section class="box" style:--hue="var(--hue-rose)">
          <header><h3>Contracts by pay per minute</h3><span>runs</span><span>a run</span><span>aUEC/min</span></header>
          {#each contracts as c (c.key)}
            <div class="ln con">
              <span class="nm"><RichText text={titleOf(c)} /></span>
              <span class="n">{c.completed}</span>
              <span class="n">{c.minutes === null ? "–" : minutes(c.minutes)}</span>
              <span class="n v">{amount(Math.round(c.perMinute))}</span>
              <i style:width="{(c.perMinute / paidBest) * 100}%"></i>
            </div>
          {/each}
        </section>
      {/if}
      {#if flows.length > 0}
        <section class="box">
          <header><h3>Money in and out</h3><span>aUEC</span></header>
          {#each flows as f (f.cause)}
            <div class="ln" style:--hue={f.net > 0 ? "var(--success)" : "var(--destructive)"}>
              <span class="nm">{CAUSE[f.cause]}</span>
              <span class="n v" class:plus={f.net > 0}>{signed(f.net)}</span>
              <i style:width="{(Math.abs(f.net) / widest) * 100}%"></i>
            </div>
          {/each}
        </section>
      {/if}
      {#if ships.length > 0}
        <section class="box" style:--hue="var(--hue-teal)">
          <header><h3>Time in each ship</h3></header>
          {#each ships as s (s.className)}
            <div class="ln">
              <span class="nm">{shipName(s.className)}{#if s.lost}<small>{s.lost} lost</small>{/if}</span>
              <span class="n v">{hours(s.ms)}</span>
              <i style:width="{(s.ms / longest) * 100}%"></i>
            </div>
          {/each}
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  .ov {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .main {
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    overflow: hidden;
  }
  .body {
    padding: 14px 18px 12px;
  }
  /* The figures are the chart's switch: the open one runs into it. */
  .tiles {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    background: var(--bg-sunk);
  }
  .tile {
    --ink: var(--primary);
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    padding: 11px 14px 10px;
    border: 0;
    border-top: 2px solid transparent;
    border-right: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: none;
    font: inherit;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .tile:last-child {
    border-right-color: transparent;
  }
  .tile:hover:not(.on) {
    background: color-mix(in srgb, var(--text) 3%, transparent);
  }
  .tile.on {
    border-top-color: var(--ink);
    border-bottom-color: transparent;
    background: var(--bg-raised);
  }
  .m-played {
    --ink: var(--hue-sky);
  }
  .m-missions {
    --ink: var(--hue-rose);
  }
  .m-hourly {
    --ink: var(--hue-sand);
  }
  .m-fights {
    --ink: var(--hue-apricot);
  }
  .lab {
    font-size: var(--text-small);
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fig {
    font-family: var(--font-display);
    font-size: 1.75rem;
    font-weight: var(--weight-bold);
    line-height: 1.1;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .on .fig {
    color: color-mix(in srgb, var(--ink) 55%, var(--text-strong));
  }
  .under {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--text-small);
    color: var(--text-faint);
    white-space: nowrap;
  }
  .under > span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .change {
    color: var(--text-dim);
  }

  .stand {
    display: grid;
    /* Three or four of them: always one full row. */
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
    min-height: 96px;
    padding: 12px 14px;
    border: 1px solid color-mix(in srgb, var(--hue) 26%, var(--border));
    border-radius: var(--radius-lg);
    background: linear-gradient(
      135deg,
      color-mix(in srgb, var(--hue) 12%, var(--bg-raised)),
      var(--bg-raised) 65%
    );
    color: var(--text);
    text-decoration: none;
    overflow: hidden;
  }
  a.card:hover {
    border-color: color-mix(in srgb, var(--hue) 60%, var(--border));
  }
  .card > * {
    position: relative;
  }
  .card .label {
    margin: 0;
  }
  .card b {
    font-size: 1.05rem;
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .card b.mono {
    font-family: var(--font-mono);
    word-break: normal;
  }
  .card .sub {
    margin-top: auto;
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .card em {
    font-style: normal;
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  .pic img {
    position: absolute;
    inset: 0 0 0 auto;
    width: 72%;
    height: 100%;
    object-fit: cover;
    -webkit-mask-image: linear-gradient(90deg, transparent, #000 75%);
    mask-image: linear-gradient(90deg, transparent, #000 75%);
  }
  .pic b,
  .pic .sub {
    max-width: 62%;
    text-shadow: 0 1px 6px var(--bg-sunk);
  }

  .split {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 0.9fr);
    gap: 12px;
    align-items: start;
  }
  .box {
    padding: 12px 14px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
  }
  .box header,
  .ln {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 12px;
    align-items: baseline;
  }
  .box:has(.con) header,
  .con {
    grid-template-columns: minmax(0, 1fr) 34px 58px 84px;
  }
  .box header {
    margin-bottom: 6px;
  }
  .box header span {
    font-size: 0.68rem;
    color: var(--text-faint);
    text-align: right;
  }
  .box h3 {
    margin: 0;
    font-size: var(--text-h3);
    color: var(--text);
  }
  .ln {
    padding: 5px 0 7px;
  }
  .nm {
    font-size: 0.875rem;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* RichText keeps line breaks; a row has one line. */
  .nm > :global(*) {
    white-space: nowrap;
  }
  .nm small {
    margin-left: 10px;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .n {
    font-family: var(--font-mono);
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
    color: var(--text-faint);
    text-align: right;
    white-space: nowrap;
  }
  .n.v {
    color: var(--text);
  }
  .n.plus {
    color: var(--success-text);
  }
  .ln i {
    grid-column: 1 / -1;
    height: 3px;
    min-width: 2px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue) 55%, transparent);
  }

  @container (width < 960px) {
    .stand {
      grid-auto-flow: row;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .stand > :last-child:nth-child(odd) {
      grid-column: 1 / -1;
    }
    .split {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    }
    .box:has(.con) {
      grid-column: 1 / -1;
    }
  }
  @container (width < 640px) {
    .tile {
      padding-inline: 9px;
    }
    .fig {
      font-size: 1.35rem;
    }
    /* The change against before gets its own line. */
    .under {
      flex-direction: column;
      gap: 1px;
    }
    .split {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
