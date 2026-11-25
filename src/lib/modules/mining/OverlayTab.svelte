<script lang="ts">
  // The Mining page's Overlay tab (board OverlayTab): the last rock the
  // overlay read over the game and this session's rocks, each one click
  // from the Calculator; what the layer needs and whether it has it; how
  // its reading goes. The rocks and the counts live Rust-side
  // (overlay_mining.rs, frontend rule 6); this page only shows them.
  import { goto } from "$app/navigation";
  import type { LoadoutView, MiningCatalogView, OverlayRockView } from "$lib/bindings";
  import { loadScanReady, miningStore, miningUi, useReading } from "$lib/state/mining.svelte";
  import { followOverlayReads, overlayTabStore } from "$lib/state/overlay.svelte";
  import { applySettings, settingsStore } from "$lib/state/settings.svelte";
  import { difficulty, int, lasersLine, namesOf, oreName, secs, steps as stepsOf, TONE_HUE } from "./format";
  import { settingOf } from "./overlayHud";

  let { catalog, loadout }: { catalog: MiningCatalogView; loadout: LoadoutView } = $props();

  $effect(() => {
    void loadScanReady();
    let stop: (() => void) | undefined;
    let gone = false;
    void followOverlayReads().then((s) => (gone ? s() : (stop = s)));
    return () => {
      gone = true;
      stop?.();
    };
  });

  const status = $derived(overlayTabStore.status);
  const rocks = $derived(status?.rocks ?? []);
  const last = $derived(rocks[0] ?? null);
  const settings = $derived(settingsStore.current);
  const names = $derived(namesOf(catalog));

  /** "COPPER (ORE)" as the app writes ores: "Copper". */
  const oreOf = (r: OverlayRockView) => {
    const n = oreName(r.view.reading.rockName ?? "");
    return n ? n.toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase()) : "Unknown rock";
  };
  const verdict = (r: OverlayRockView) => {
    const y = r.view.report?.yours;
    return y ? difficulty(y.eval, y.guide) : { word: "No laser", tone: "faint" as const };
  };
  const timeOf = (r: OverlayRockView) => new Date(r.at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  /** The setting the window is kept at, as the overlay names it. */
  const keepOf = (r: OverlayRockView): { value: string; word: string } => {
    const g = r.view.report?.yours?.guide;
    if (!g || g.balance === null) return { value: "skip", word: "" };
    if (g.tooMuchPower) return { value: "min", word: "pulse" };
    const s = settingOf(stepsOf(g).find((x) => x.tone === "good")?.act ?? "");
    if (!s) return { value: "—", word: "" };
    return { value: s.kind === "pct" ? `${s.pct}%` : s.kind, word: "keep" };
  };
  const open = (r: OverlayRockView) => {
    useReading(r.view.reading, new Date(r.at));
    miningUi.view = "calc";
  };

  const layerOn = $derived(!!settings?.overlay_enabled && (settings.overlay_layers ?? []).includes("mining"));
  const based = $derived(
    miningStore.state?.saved.find((s) => s.id === miningStore.state?.basedOn && s.owner === null) ?? null,
  );
  const gear = $derived(lasersLine(loadout, names));
  const reads = $derived(status?.reads ?? null);
</script>

<div class="grid">
  <div class="col">
    <section class="card box">
      <p class="label">Last rock over the game</p>
      {#if last}
        {@const v = verdict(last)}
        {@const k = keepOf(last)}
        {@const e = last.view.report?.yours?.eval ?? null}
        {@const d = e?.difficulty ?? null}
        <div class="now">
          <div class="plate">
            <div class="row">
              <span class="ore">{oreOf(last)}</span>
              <span class="mass">{int(last.view.reading.mass ?? 0)} t</span>
              <span class="hue-chip" style:--hue={TONE_HUE[v.tone]}>{v.word}</span>
            </div>
            <div class="big"><b>{k.value}</b>{#if k.word}<span>{k.word}</span>{/if}</div>
          </div>
          <div class="side">
            <div class="stat-tiles">
              {#if d}
                <div class="stat-tile"><b>{Math.round(d.controlled * 100)}</b><span>crack</span></div>
                <div class="stat-tile"><b>{secs(d.medianTimeS)}</b><span>time</span></div>
              {/if}
              {#if last.view.report}
                <div class="stat-tile"><b>{last.view.report.rock.scu.toFixed(1)}</b><span>SCU ore</span></div>
              {/if}
              {#if e && last.view.report}
                <div class="stat-tile">
                  <b>{int(e.margin * last.view.report.rock.mass)} t</b><span>max mass</span>
                </div>
              {/if}
            </div>
            <div class="acts">
              <button class="btn primary" onclick={() => open(last)}>Open in Calculator</button>
            </div>
          </div>
        </div>
      {:else}
        <p class="dim">None yet. Scan a rock with the overlay on and it shows here.</p>
      {/if}
    </section>

    {#if rocks.length > 1}
      <section class="card box">
        <p class="label">This session's rocks</p>
        <div class="rows">
          {#each rocks as r (r.at)}
            {@const v = verdict(r)}
            <button class="r" onclick={() => open(r)} title="Open in Calculator">
              <span class="ore">{oreOf(r)}</span>
              <span class="m">{int(r.view.reading.mass ?? 0)} t</span>
              <span><span class="hue-chip" style:--hue={TONE_HUE[v.tone]}>{v.word}</span></span>
              <span class="t">{timeOf(r)}</span>
            </button>
          {/each}
        </div>
      </section>
    {/if}
  </div>

  <div class="col">
    <section class="card box">
      <p class="label">Over the game</p>
      <div class="needs">
        <div class="c" class:no={!layerOn}>
          {@render mark(layerOn)}
          <span>
            <b>{layerOn ? "Overlay on, mining layer on" : !settings?.overlay_enabled ? "Overlay off" : "Mining layer off"}</b>
          </span>
          <button class="btn" class:primary={!layerOn} onclick={() => goto("/settings/overlay")}>Settings</button>
        </div>
        {#if settings?.telemetry_enabled}
          <div class="c">
            {@render mark(true)}
            <span><b>Reads only in mining ships</b><small>Telemetry tells it which ship you sit in</small></span>
            <span></span>
          </div>
        {:else}
          <div class="c no">
            {@render mark(false)}
            <span>
              <b>Reads in every vehicle</b><small>Telemetry is off, so it can't tell a mining ship from a fighter</small>
            </span>
            <button class="btn primary" onclick={() => void applySettings({ telemetry_enabled: true })}>
              Turn on telemetry
            </button>
          </div>
        {/if}
        {#if miningStore.scanReady === false}
          <div class="c no">
            {@render mark(false)}
            <span><b>No reader data on this machine</b><small>It's built from your install's HUD font</small></span>
            <span></span>
          </div>
        {:else if status?.problem}
          <div class="c no">
            {@render mark(false)}
            <span><b>Can't read scans</b><small>{status.problem}</small></span>
            <span></span>
          </div>
        {:else if miningStore.scanReady}
          <div class="c">
            {@render mark(true)}
            <span><b>Reader data built</b><small>From your install's HUD font</small></span>
            <span></span>
          </div>
        {/if}
        <div class="c" class:no={!loadout.lasers.length}>
          {@render mark(loadout.lasers.length > 0)}
          <span>
            {#if loadout.lasers.length}
              <b>Solves with your Calculator loadout</b><small>{based ? `${based.name}: ${gear}` : gear}</small>
            {:else}
              <b>No laser in your Calculator loadout</b><small>Every rock would read "No laser"</small>
            {/if}
          </span>
          <button class="btn" onclick={() => (miningUi.view = "calc")}>Change</button>
        </div>
      </div>
    </section>

    {#if reads && reads.panels > 0}
      <section class="card box">
        <p class="label">Reading</p>
        <div class="stat-tiles">
          <div class="stat-tile"><b>{reads.confirmed} of {reads.panels}</b><span>confirmed</span></div>
          {#if reads.readMs !== null}
            <div class="stat-tile"><b>{(reads.readMs / 1000).toFixed(2)} s</b><span>a read</span></div>
          {/if}
          <div class="stat-tile"><b>{rocks.length}</b><span>rocks</span></div>
        </div>
      </section>
    {/if}
  </div>
</div>

{#snippet mark(ok: boolean)}
  <svg viewBox="0 0 24 24" aria-hidden="true">
    {#if ok}<path d="M5 12.5 10 17 19 7" />{:else}<path d="M6 6l12 12M18 6 6 18" />{/if}
  </svg>
{/snippet}

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  @media (max-width: 900px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }
  .box {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .label,
  .dim {
    margin: 0;
  }
  .now {
    display: flex;
    gap: 18px;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  /* The layer's card as it sits over the game. */
  .plate {
    width: 250px;
    flex: none;
    box-sizing: border-box;
    padding: 12px 14px;
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--bg-sunk) 90%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .plate .row {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .plate .row .hue-chip {
    margin-left: auto;
  }
  .ore {
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--text-strong);
  }
  .mass,
  .m,
  .t {
    font-family: var(--font-mono);
    font-size: 0.82rem;
    color: var(--text-dim);
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .big b {
    font-family: var(--font-display);
    font-size: 2.4rem;
    line-height: 1;
    color: var(--text-strong);
  }
  .big span {
    font-family: var(--font-display);
    color: var(--text-dim);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .rows {
    display: flex;
    flex-direction: column;
  }
  .r {
    all: unset;
    cursor: pointer;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 92px 130px 64px;
    align-items: center;
    gap: 12px;
    padding: 9px 4px;
    border-top: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .r:first-child {
    border-top-color: transparent;
  }
  .r:hover {
    background: var(--accent-fill);
  }
  .r:focus-visible {
    outline: 2px solid var(--accent);
  }
  .r .m,
  .r .t {
    text-align: right;
  }
  .needs {
    display: flex;
    flex-direction: column;
  }
  .c {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 9px 2px;
    border-top: 1px solid var(--border);
  }
  .c:first-child {
    border-top: 0;
  }
  .c svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: var(--good);
    stroke-width: 2.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .c.no svg {
    stroke: var(--warn);
  }
  .c b {
    font-weight: 500;
    color: var(--text-strong);
  }
  .c small {
    display: block;
    color: var(--text-dim);
    font-size: 0.8rem;
  }
  .c.no {
    background: color-mix(in srgb, var(--warn) 8%, transparent);
    border-radius: var(--radius);
    border-top-color: transparent;
    padding: 10px;
  }
</style>
