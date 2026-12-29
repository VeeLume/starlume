<script lang="ts">
  // The Overlay page (decision 01a21715, board OverlayPage on the Starlume
  // Design canvas): the overlay over the game as a feature of its own, like
  // Discord. Its switch and how it behaves beside other windows; a tab per
  // layer, each with a preview of the game and its parts: the mining layer's
  // two plates, each on or off, with the facts the player picks, the
  // navigation layer's one, the thirst and hunger chips, the "No air" sign and the stopping distances. Everything
  // is AppSettings (overlay_*); the overlay window follows a change at once
  // (settings:changed). The window itself is the /hud route.
  import { Segmented, Settings, Switch } from "@veelume/ui";
  import { goto } from "$app/navigation";
  import { commands, type OverlayDebugMode, type NoAirSettings, type OverlayMiningSettings, type PullUpSettings } from "$lib/bindings";
  import { applySettings, loadSettings, settingsStore } from "$lib/state/settings.svelte";
  import { miningUi } from "$lib/state/mining.svelte";
  import OverlayPreview from "$lib/modules/mining/OverlayPreview.svelte";
  import NavPreview from "$lib/maps/way/NavPreview.svelte";
  import NeedsPreview from "$lib/overlay/NeedsPreview.svelte";
  import NoAirPreview from "$lib/overlay/NoAirPreview.svelte";
  import StopsPreview from "$lib/overlay/StopsPreview.svelte";
  import { NEEDS_PARTS } from "$lib/overlay/needs";
  import { NAV_FACTS } from "$lib/maps/way/plate";
  import { LIVE_FACTS, ROCK_FACTS } from "$lib/modules/mining/plates";
  import { checkedNote, type Seat } from "$lib/modules/mining/checked";
  import { telemetryStore, watchTelemetry } from "$lib/state/telemetry.svelte";
  import { onMount } from "svelte";

  const settings = $derived(settingsStore.current);
  const mining = $derived(settings?.overlay_mining);
  let error = $state("");
  let exeInput = $state("");

  type LayerId = "mining" | "nav" | "needs" | "air" | "stops" | "qt";
  // Page-local UI state (frontend rule 1): the open layer and the zoom.
  let layer = $state<LayerId>("mining");
  let zoom = $state<"whole" | "close">("whole");

  onMount(async () => {
    await loadSettings();
    exeInput = settingsStore.current?.overlay_debug.exe ?? "";
  });

  async function apply(patch: Parameters<typeof applySettings>[0]) {
    error = "";
    const err = await applySettings(patch);
    if (err) error = err.message;
  }
  function applyMining(patch: Partial<OverlayMiningSettings>) {
    if (!mining) return;
    void apply({ overlay_mining: { ...mining, ...patch } });
  }
  function toggleFact(list: "rock_facts" | "live_facts", id: string) {
    if (!mining) return;
    const now = mining[list];
    applyMining({ [list]: now.includes(id) ? now.filter((f) => f !== id) : [...now, id] });
  }
  function toggleLayer(id: string, on: boolean) {
    if (!settings) return;
    const rest = (settings.overlay_layers ?? []).filter((l) => l !== id);
    void apply({ overlay_layers: on ? [...rest, id] : rest });
  }

  // The ship you sit in, for the note on what is checked: the telemetry
  // store, followed only while its opt-in is on (no poll of its own).
  $effect(() => {
    if (settings?.telemetry_enabled) return watchTelemetry();
  });
  const seat = $derived.by((): Seat => {
    if (!settings?.telemetry_enabled) return { kind: "unknown" };
    const snap = telemetryStore.status === "connected" ? telemetryStore.snapshot : null;
    const vehicle = snap?.actor?.locomotion === "seated" ? snap.vehicle : null;
    return vehicle ? { kind: "ship", ship: vehicle.class_name } : { kind: "none" };
  });
  const note = $derived(checkedNote(seat));

  const miningOn = $derived(!!settings?.overlay_layers?.includes("mining"));
  const navOn = $derived(!!settings?.overlay_layers?.includes("nav"));
  const needsOn = $derived(!!settings?.overlay_layers?.includes("needs"));
  const airOn = $derived(!!settings?.overlay_layers?.includes("air"));
  const stopsOn = $derived(!!settings?.overlay_layers?.includes("stops"));
  /** The layers that draw something. */
  const shown = $derived({
    mining: !!settings?.overlay_enabled && miningOn,
    nav: !!settings?.overlay_enabled && !!settings?.telemetry_enabled && navOn,
    needs: !!settings?.overlay_enabled && !!settings?.telemetry_enabled && needsOn,
    air: !!settings?.overlay_enabled && !!settings?.telemetry_enabled && airOn,
    stops: !!settings?.overlay_enabled && !!settings?.telemetry_enabled && stopsOn,
    qt: false,
  });
  const nav = $derived(settings?.overlay_nav);
  function toggleNavFact(id: string) {
    const now = nav?.hidden ?? [];
    void apply({ overlay_nav: { hidden: now.includes(id) ? now.filter((f) => f !== id) : [...now, id] } });
  }

  const needs = $derived(settings?.overlay_needs);
  function toggleNeedsPart(id: string) {
    const now = needs?.hidden ?? [];
    void apply({ overlay_needs: { keep: needs?.keep ?? false, hidden: now.includes(id) ? now.filter((f) => f !== id) : [...now, id] } });
  }

  const pullUp = $derived(settings?.pull_up);
  function applyPullUp(patch: Partial<PullUpSettings>) {
    if (pullUp) void apply({ pull_up: { ...pullUp, ...patch } });
  }
  let playing = $state(false);
  async function hear(test: (volume: number) => ReturnType<typeof commands.pullUpTest>, volume: number) {
    playing = true;
    error = "";
    const res = await test(volume);
    playing = false;
    if (res.status === "error") error = res.error.message;
  }
  const hearPullUp = () => void hear(commands.pullUpTest, pullUp?.volume ?? 70);

  const noAir = $derived(settings?.no_air);
  function applyNoAir(patch: Partial<NoAirSettings>) {
    if (noAir) void apply({ no_air: { ...noAir, ...patch } });
  }
  const hearNoAir = () => void hear(commands.noAirTest, noAir?.volume ?? 70);

  const BESIDE = [
    { value: "keep", label: "Keep it up" },
    { value: "hide", label: "Hide it" },
  ];
  const ZOOMS = [
    { value: "whole", label: "Whole screen" },
    { value: "close", label: "Close up" },
  ];
  const MODES: { value: OverlayDebugMode; label: string }[] = [
    { value: "off", label: "Over the game" },
    { value: "always", label: "Always" },
    { value: "follow", label: "Over a program" },
  ];
  const LAYERS: { id: LayerId; label: string; later: boolean }[] = [
    { id: "mining", label: "Mining", later: false },
    { id: "nav", label: "Navigation", later: false },
    { id: "needs", label: "Thirst and hunger", later: false },
    { id: "air", label: "No air", later: false },
    { id: "stops", label: "Stopping distance", later: false },
    { id: "qt", label: "Quantum exits", later: true },
  ];
</script>

{#snippet volume(value: number, set: (volume: number) => void, test: () => void)}
  <label class="volume">
    <span>Volume</span>
    <input type="range" min="10" max="100" step="5" {value} onchange={(e) => set(e.currentTarget.valueAsNumber)} />
    <output>{value} %</output>
  </label>
  <button class="btn" disabled={playing} onclick={test}>Hear it</button>
{/snippet}

<div class="ov-page">
  <header class="ov-head">
    <h1>Overlay</h1>
    {#if settings}
      <span class="ov-mark" class:on={settings.overlay_enabled}><i></i>{settings.overlay_enabled ? "Shows over the game" : "Off"}</span>
    {/if}
  </header>

  {#if settings && mining}
    <Settings.Section>
      <Settings.Row
        label="Show over the game"
        hint="A click-through layer over Star Citizen while you can see the game. It closes when the game ends."
      >
        <Switch label="Show over the game" checked={settings.overlay_enabled} onchange={(v) => apply({ overlay_enabled: v })} />
      </Settings.Row>
      <Settings.Row
        label="When another window is in front"
        hint="On your other screen or beside the game. A window over the plates always hides them, and so does the game minimised."
      >
        <Segmented
          options={BESIDE}
          value={settings.overlay_keep_beside ? "keep" : "hide"}
          onchange={(v) => apply({ overlay_keep_beside: v === "keep" })}
        />
      </Settings.Row>
    </Settings.Section>

    <div class="tabs" role="tablist" aria-label="Layers">
      {#each LAYERS as l (l.id)}
        <button role="tab" class="tab" class:active={layer === l.id} aria-selected={layer === l.id} onclick={() => (layer = l.id)}>
          <i class="dot" class:on={shown[l.id]}></i>{l.label}{#if l.later}<span class="later">later</span>{/if}
        </button>
      {/each}
    </div>

    {#if layer === "mining"}
      <div class="layer-head">
        <span class="txt">
          <b>Mining</b>
          <span>Reads the game's scan panel and the charge, and solves the rock with your Calculator loadout.</span>
        </span>
        <button
          class="btn"
          onclick={() => {
            miningUi.view = "calc";
            void goto("/mining");
          }}>Open the Calculator</button
        >
        <Switch label="Mining layer" checked={miningOn} onchange={(v) => toggleLayer("mining", v)} />
      </div>

      <div class="prev-bar">
        <span class="label">Preview, a Golem on a 13,481 t copper rock</span>
        <Segmented options={ZOOMS} value={zoom} onchange={(v) => (zoom = v as "whole" | "close")} />
      </div>
      <OverlayPreview settings={mining} on={shown.mining} {zoom} />

      <div class="parts">
        <section class="part">
          <div class="part-head">
            <span class="txt"><b>Rock plate</b><span>Right of SCAN RESULTS. Changes once a scan.</span></span>
            <Switch label="Rock plate" checked={mining.rock} onchange={(v) => applyMining({ rock: v })} />
          </div>
          <div class="facts">
            <span class="fact on fixed">Status</span>
            {#each ROCK_FACTS as f (f.id)}
              <button class="fact" class:on={mining.rock_facts.includes(f.id)} aria-pressed={mining.rock_facts.includes(f.id)} onclick={() => toggleFact("rock_facts", f.id)}>{f.label}</button>
            {/each}
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt"><b>Live plate</b><span>Under the LASER readout, where you look while breaking.</span></span>
            <Switch label="Live plate" checked={mining.live} onchange={(v) => applyMining({ live: v })} />
          </div>
          <div class="facts">
            <span class="fact on fixed">What to do now</span>
            {#each LIVE_FACTS as f (f.id)}
              <button class="fact" class:on={mining.live_facts.includes(f.id)} aria-pressed={mining.live_facts.includes(f.id)} onclick={() => toggleFact("live_facts", f.id)}>{f.label}</button>
            {/each}
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt"><b>Where the plates sit</b><span>Beside the game's scan panel and laser readout, scaled to your screen.</span></span>
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>Only in mining ships</b>
              <span>
                {#if settings.telemetry_enabled}
                  The game's telemetry tells it which ship you sit in.
                {:else}
                  Needs the game's telemetry, which is off: it reads in every vehicle.
                {/if}
              </span>
            </span>
            {#if settings.telemetry_enabled}
              <Switch label="Only in mining ships" checked={mining.ships_only} onchange={(v) => applyMining({ ships_only: v })} />
            {:else}
              <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
            {/if}
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>What is checked</b>
              {#each note as line (line)}<span>{line}</span>{/each}
            </span>
          </div>
        </section>
      </div>
    {:else if layer === "nav" && nav}
      <div class="layer-head">
        <span class="txt">
          <b>Navigation</b>
          <span>The way to the point you fly to. Pick one on the Map: open an outpost, or right-click the ground.</span>
        </span>
        <a class="btn" href="/map">Open the Map</a>
        <Switch label="Navigation layer" checked={navOn} onchange={(v) => toggleLayer("nav", v)} />
      </div>
      <NavPreview settings={nav} on={shown.nav} />
      <div class="parts">
        <section class="part">
          <div class="part-head">
            <span class="txt"><b>On the plate</b><span>Low in the middle of the screen. When to brake shows up shortly before, the ground only when you fly into it. The plate goes once you have landed there. Without a target it only shows the travel height, while you fly lower than that in navigation mode.</span></span>
          </div>
          <div class="facts">
            <span class="fact on fixed">Turn</span>
            <span class="fact on fixed">Distance</span>
            <span class="fact on fixed">How far off it may be</span>
            {#each NAV_FACTS as f (f.id)}
              <button class="fact" class:on={!nav.hidden?.includes(f.id)} aria-pressed={!nav.hidden?.includes(f.id)} onclick={() => toggleNavFact(f.id)}>{f.label}</button>
            {/each}
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>Your ship's position</b>
              <span>
                {#if settings.telemetry_enabled}
                  Worked out from the game's telemetry: it is known after a jump to an outpost or on flying into one, and gets less sure on the way.
                {:else}
                  Needs the game's telemetry, which is off.
                {/if}
              </span>
            </span>
            {#if !settings.telemetry_enabled}
              <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
            {/if}
          </div>
          {#if settings.telemetry_enabled}
            <div class="part-head">
              <span class="txt">
                <b>Read it off the screen</b>
                <span>Exact, for the Map too, while <code>r_DisplayInfo 1</code> is on in the game's console. Starlume looks at the top right corner of the game about once a second and keeps no picture of it.</span>
              </span>
              <Switch label="Read the position off the screen" checked={settings.nav_display} onchange={(v) => void apply({ nav_display: v })} />
            </div>
          {/if}
        </section>
        {#if pullUp}
          <section class="part">
            <div class="part-head">
              <span class="txt">
                <b>Pull up</b>
                <span>
                  {#if settings.telemetry_enabled}
                    Spoken when you are about to hit the ground hard, with or without a target, also while the overlay is off. Too fast in nav mode, it says SCM first: that brakes hardest. A mountain ahead counts too while your position is read off the screen.
                  {:else}
                    Needs the game's telemetry, which is off.
                  {/if}
                </span>
              </span>
              {#if settings.telemetry_enabled}
                <Switch label="Say pull up" checked={pullUp.on} onchange={(v) => applyPullUp({ on: v })} />
              {:else}
                <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
              {/if}
            </div>
            {#if settings.telemetry_enabled}
              <div class="part-head">
                {@render volume(pullUp.volume, (v) => applyPullUp({ volume: v }), hearPullUp)}
              </div>
            {/if}
          </section>
        {/if}
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>When to brake</b>
              <span>For your ship with its stock thrusters, without cargo or boost. Heavily loaded, brake earlier.</span>
            </span>
          </div>
        </section>
      </div>
    {:else if layer === "needs" && needs}
      <div class="layer-head">
        <span class="txt">
          <b>Thirst and hunger</b>
          <span>How full you are while you drink or eat, and a reminder before the game shows it in red.</span>
        </span>
        <Switch label="Thirst and hunger layer" checked={needsOn} onchange={(v) => toggleLayer("needs", v)} />
      </div>
      <NeedsPreview on={shown.needs} />
      <div class="parts">
        <section class="part">
          <div class="part-head">
            <span class="txt"><b>When it shows</b><span>Small, below the game's own status cards, and gone again after 15 seconds.</span></span>
          </div>
          <div class="facts">
            {#each NEEDS_PARTS as p (p.id)}
              <button class="fact" class:on={!needs.hidden?.includes(p.id)} aria-pressed={!needs.hidden?.includes(p.id)} disabled={needs.keep} onclick={() => toggleNeedsPart(p.id)}>{p.label}</button>
            {/each}
          </div>
          <div class="part-head">
            <span class="txt"><b>Keep it up</b><span>Always there, not only for a moment.</span></span>
            <Switch label="Keep it up" checked={needs.keep ?? false} onchange={(v) => void apply({ overlay_needs: { hidden: needs.hidden ?? [], keep: v } })} />
          </div>
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>The minutes</b>
              <span>
                {#if settings.telemetry_enabled}
                  About, until the game shows it in red at 25 %, by how fast it falls right now. Sitting lasts longer than walking.
                {:else}
                  Needs the game's telemetry, which is off.
                {/if}
              </span>
            </span>
            {#if !settings.telemetry_enabled}
              <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
            {/if}
          </div>
        </section>
      </div>
    {:else if layer === "stops"}
      <div class="layer-head">
        <span class="txt">
          <b>Stopping distance</b>
          <span>How far you still fly at your speed, for each side of the ship you fly ahead with. The shortest one is lit.</span>
        </span>
        <Switch label="Stopping distance layer" checked={stopsOn} onchange={(v) => toggleLayer("stops", v)} />
      </div>
      <StopsPreview on={shown.stops} />
      <div class="parts">
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>Your ship</b>
              <span>
                {#if settings.telemetry_enabled}
                  With its own thrusters, without boost. Fly straight at full thrust in space, once forward and once back, and it counts what you carry outside too.
                {:else}
                  Needs the game's telemetry, which is off.
                {/if}
              </span>
            </span>
            {#if !settings.telemetry_enabled}
              <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
            {/if}
          </div>
        </section>
      </div>
    {:else if layer === "air" && noAir}
      <div class="layer-head">
        <span class="txt">
          <b>No air</b>
          <span>A sign in front of you while there is nothing to breathe, most often with the helmet off, and your health with it.</span>
        </span>
        <Switch label="No air layer" checked={airOn} onchange={(v) => toggleLayer("air", v)} />
      </div>
      <NoAirPreview on={shown.air} />
      <div class="parts">
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>Say it</b>
              <span>
                {#if settings.telemetry_enabled}
                  Spoken until you can breathe again, also while the overlay is off. Without air you often hear nothing of the game.
                {:else}
                  Needs the game's telemetry, which is off.
                {/if}
              </span>
            </span>
            {#if settings.telemetry_enabled}
              <Switch label="Say no air" checked={noAir.on} onchange={(v) => applyNoAir({ on: v })} />
            {:else}
              <button class="btn" onclick={() => void apply({ telemetry_enabled: true })}>Turn on telemetry</button>
            {/if}
          </div>
          {#if settings.telemetry_enabled}
            <div class="part-head">{@render volume(noAir.volume, (v) => applyNoAir({ volume: v }), hearNoAir)}</div>
          {/if}
        </section>
        <section class="part">
          <div class="part-head">
            <span class="txt">
              <b>How it knows</b>
              <span>The game says what you breathe. With the helmet on that stays full, without air it is gone within a second, or bit by bit in a ship that loses its air. Not checked in poisonous air.</span>
            </span>
          </div>
        </section>
      </div>
    {:else}
      <div class="soon">
        <b>Quantum exits</b>
        <span>Its own preview and parts come with the layer.</span>
      </div>
    {/if}

    {#if import.meta.env.DEV}
      <Settings.Section title="Debug (dev builds)">
        <Settings.Row label="Show it" hint="Where the overlay shows instead of over the game.">
          <Segmented
            options={MODES}
            value={settings.overlay_debug.mode}
            onchange={(v) => apply({ overlay_debug: { ...settings.overlay_debug, mode: v as OverlayDebugMode } })}
          />
        </Settings.Row>
        {#if settings.overlay_debug.mode === "follow"}
          <Settings.Row label="Program" hint="Shown while this program's window is in front.">
            <input
              class="input"
              placeholder="notepad.exe"
              bind:value={exeInput}
              onchange={() => apply({ overlay_debug: { ...settings.overlay_debug, exe: exeInput.trim() } })}
            />
          </Settings.Row>
        {/if}
      </Settings.Section>
    {/if}

    {#if error}<p class="error">{error}</p>{/if}
  {/if}
</div>

<style>
  .ov-page {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 1040px;
  }
  .ov-head {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 26px;
  }
  .ov-head h1 {
    margin: 0;
    line-height: 1;
    letter-spacing: 0.02em;
  }
  .ov-mark {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .ov-mark i,
  .tab .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-faint);
  }
  .ov-mark.on i,
  .tab .dot.on {
    background: var(--success);
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .later {
    font-family: var(--font-mono);
    font-size: 0.68rem;
    color: var(--text-faint);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    padding: 0 7px;
  }
  .layer-head,
  .part-head {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .txt b {
    font-weight: 500;
    color: var(--text-strong);
  }
  .txt span {
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .prev-bar {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .prev-bar .label {
    flex: 1;
    margin: 0;
  }
  .parts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 12px;
    align-items: start;
  }
  .part {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }
  .volume {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .part-head .btn {
    flex: none;
    white-space: nowrap;
  }
  .volume input {
    flex: 1;
    min-width: 0;
  }
  .volume output {
    min-width: 5ch;
    text-align: right;
    font-family: var(--font-mono);
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .fact {
    all: unset;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    height: 28px;
    padding: 0 10px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  .fact.on {
    border-color: color-mix(in srgb, var(--primary) 60%, var(--border));
    background: var(--accent-fill-faint);
    color: var(--text-strong);
  }
  .fact:disabled {
    cursor: default;
    opacity: 0.5;
  }
  .fact.fixed {
    cursor: default;
    opacity: 0.8;
  }
  .fact:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .soon {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 280px;
    border: 1px dashed var(--border);
    border-radius: var(--radius-lg);
    color: var(--text-dim);
  }
  .soon b {
    font-family: var(--font-display);
    color: var(--text-strong);
  }
  .error {
    color: var(--destructive-text);
  }
</style>
