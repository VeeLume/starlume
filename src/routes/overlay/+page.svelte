<script lang="ts">
  // The Overlay page (decision 01a21715, board OverlayHome2 on the Starlume
  // Design canvas): everything the overlay can show in one list, each with its
  // switch; the game with the pieces at their places, which are dragged there;
  // and what the picked one shows, says, needs, and how large it is. All of it
  // is AppSettings (overlay_*), which the overlay window follows at once
  // (settings:changed), but for the pictures it is arranged on
  // (overlay_setup.rs). The window itself is the /hud route.
  import { onMount } from "svelte";
  import { Button, Segmented, Select, Switch } from "@veelume/ui";
  import { Slider } from "@veelume/ui/lab";
  import { ArrowDown, ArrowUp, CircleStop, Navigation, Pickaxe, Rocket, TriangleAlert, Utensils, Zap } from "lucide-svelte";
  import { commands, type OverlayDebugMode, type OverlayPlace, type OverlaySize } from "$lib/bindings";
  import PageBar from "$lib/components/PageBar.svelte";
  import { checkedNote, type Seat } from "$lib/modules/mining/checked";
  import Pictures from "$lib/overlay/Pictures.svelte";
  import { GROUPS, isOn, isWarning, type PieceId, show, shows, spotFor, turn } from "$lib/overlay/pieces";
  import type { Moment } from "$lib/overlay/shown";
  import SetupBar from "$lib/overlay/SetupBar.svelte";
  import { isOwn, ownSetups, pictureOf, placesIn, put, type SetupId, setupOptions, shipName } from "$lib/overlay/setups";
  import { SIZES, type SpotId } from "$lib/overlay/spots";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import { loadMiningState, miningStore } from "$lib/state/mining.svelte";
  import { followOverlayReads, loadPictures, overlayPictures, overlayTabStore } from "$lib/state/overlay.svelte";
  import { applySettings, loadSettings, settingsStore } from "$lib/state/settings.svelte";
  import { loadShips, shipsStore } from "$lib/state/ships.svelte";
  import { telemetryStore, watchTelemetry } from "$lib/state/telemetry.svelte";

  const ICONS = {
    rock: Pickaxe,
    laser: Zap,
    course: Navigation,
    stops: Rocket,
    needs: Utensils,
    air: TriangleAlert,
    pull: ArrowUp,
    brake: CircleStop,
    down: ArrowDown,
  };
  const HUES: Record<string, string> = { Mining: "apricot", Flying: "sky", You: "teal", Warnings: "rose" };
  const BESIDE = [
    { value: "keep", label: "Stays up beside other windows" },
    { value: "hide", label: "Hides behind other windows" },
  ];
  const MODES: { value: OverlayDebugMode; label: string }[] = [
    { value: "off", label: "Over the game" },
    { value: "always", label: "Always" },
    { value: "follow", label: "Over a program" },
  ];
  /** How it knows, where that is not plain. */
  const HOW: Partial<Record<PieceId, string>> = {
    course: "Your position is known after a jump to an outpost or on flying into one, and gets less sure on the way.",
    stops: "With your ship's own thrusters, without boost. Fly straight at full thrust in space, once forward and once back, and it counts what you carry outside too.",
    needs: "The minutes count down to 25%, by how fast it falls right now. It goes again after 15 seconds.",
    air: "The game says what you breathe. Not checked in poisonous air.",
    pull: "With or without a target. A mountain ahead counts while your position is read off the screen.",
    brake: "For your ship with its own thrusters, without cargo or boost. Heavily loaded, brake earlier.",
  };

  const settings = $derived(settingsStore.current);
  let picked = $state<PieceId>("course");
  const piece = $derived(GROUPS.flatMap((g) => g.pieces).find((p) => p.id === picked)!);
  const spot = $derived(spotFor(picked));
  const mining = $derived(picked === "rock" || picked === "laser");
  const telemetry = $derived(!!settings?.telemetry_enabled);

  let error = $state("");
  let exe = $state("");
  onMount(() => {
    void loadMiningState();
    void loadPictures();
    // The ships' names; without the game's data they go by their class.
    void ensureChannel().then((c) => (c && !shipsStore.ships ? loadShips(c) : undefined));
    void loadSettings().then(() => (exe = settingsStore.current?.overlay_debug.exe ?? ""));
    const reads = followOverlayReads();
    return () => void reads.then((stop) => stop());
  });

  // What the course's example shows. Its charts come up only at their moment, so
  // switching them goes there.
  let moment = $state<Moment>("way");
  function showFact(fact: string, on: boolean) {
    if (!settings) return;
    if (picked === "course") {
      if (fact === "chart" && moment === "way") moment = "down";
      else if (fact === "height") moment = "way";
    }
    void apply(show(picked, fact, on, settings));
  }

  async function apply(patch: Parameters<typeof applySettings>[0]) {
    error = "";
    const err = await applySettings(patch);
    if (err) error = err.message;
  }
  /** `null`: put back, to where it is in every ship or stood first. */
  async function place(id: SpotId, to: OverlayPlace | null) {
    if (settings) await apply(put(settings, ship, id, to));
  }
  /** A piece of the picture; the warnings' sign is the picked one's. */
  function pickSpot(id: SpotId) {
    if (id !== "warnings") picked = id;
  }

  // What is spoken, also without the overlay.
  const voice = $derived(picked === "pull" ? settings?.pull_up : picked === "air" ? settings?.no_air : undefined);
  function say(patch: { on?: boolean; volume?: number }) {
    if (!settings) return;
    void apply(picked === "pull" ? { pull_up: { ...settings.pull_up, ...patch } } : { no_air: { ...settings.no_air, ...patch } });
  }
  let playing = $state(false);
  async function hear() {
    if (!voice) return;
    playing = true;
    error = "";
    const res = await (picked === "pull" ? commands.pullUpTest : commands.noAirTest)(voice.volume);
    playing = false;
    if (res.status === "error") error = res.error.message;
  }

  // The rocks are solved with the Calculator's lasers.
  const lasers = $derived(miningStore.loadout.lasers.length);
  const based = $derived(miningStore.state?.saved.find((s) => s.id === miningStore.state?.basedOn && s.owner === null)?.name ?? "");
  const status = $derived(overlayTabStore.status);

  // The ship you sit in, for the note on what is checked: followed only while
  // its opt-in is on (no poll of its own).
  $effect(() => {
    if (telemetry) return watchTelemetry();
  });
  const seat = $derived.by((): Seat => {
    if (!telemetry) return { kind: "unknown" };
    const snap = telemetryStore.status === "connected" ? telemetryStore.snapshot : null;
    const vehicle = snap?.actor?.locomotion === "seated" ? snap.vehicle : null;
    return vehicle ? { kind: "ship", ship: vehicle.class_name } : { kind: "none" };
  });
  const checked = $derived(checkedNote(seat));

  // Which ship is arranged: the one you sit in when it has its own places, as
  // those are the ones over the game then, until you pick.
  const inShip = $derived(seat.kind === "ship" ? seat.ship : null);
  const withOwn = $derived(settings ? ownSetups(settings, overlayPictures.all) : []);
  let asked = $state<SetupId | undefined>(undefined);
  const ship = $derived(asked !== undefined ? asked : inShip && withOwn.includes(inShip) ? inShip : null);
  const setups = $derived(setupOptions(shipsStore.ships, inShip, withOwn, ship));
  const places = $derived(settings ? placesIn(settings, ship) : {});
  const at = $derived(places[spot]);
  const own = $derived(!!settings && isOwn(settings, ship, spot));
</script>

{#snippet toggle(label: string, on: boolean, set: (on: boolean) => void, hint = "")}
  <div class="row">
    <span><b>{label}</b>{#if hint}<small>{hint}</small>{/if}</span>
    <Switch {label} checked={on} onchange={set} />
  </div>
{/snippet}

<PageBar title="Overlay">
  {#snippet start()}
    {#if settings}
      <span class="all">
        <Switch label="Show over the game" checked={settings.overlay_enabled} onchange={(v) => void apply({ overlay_enabled: v })} />
        Show over the game
      </span>
    {/if}
  {/snippet}
  {#if settings}
    <span class="all light" data-tip="Over a bright sky or snow the shade behind the text gets darker, so that it stays readable">
      <Switch label="Darker where the game is bright" checked={settings.overlay_dark} onchange={(v) => void apply({ overlay_dark: v })} />
      Darker where the game is bright
    </span>
    <Select
      label="When another window is in front"
      options={BESIDE}
      value={settings.overlay_keep_beside ? "keep" : "hide"}
      onchange={(v) => void apply({ overlay_keep_beside: v === "keep" })}
    />
  {/if}
</PageBar>

{#if settings}
  <div class="page">
    <div class="cols">
      <nav aria-label="What the overlay shows">
        {#each GROUPS as g (g.name)}
          <h3>{g.name}</h3>
          {#each g.pieces as p (p.id)}
            {@const Icon = ICONS[p.id]}
            {@const on = isOn(p.id, settings)}
            {@const lacks = !telemetry && g.name !== "Mining"}
            <div class="item" class:picked={picked === p.id} class:off={!on}>
              <button type="button" aria-pressed={picked === p.id} onclick={() => (picked = p.id)}>
                <span class="tile" style:--hue="var(--hue-{HUES[g.name]})"><Icon size={16} /></span>
                <span><b>{p.name}</b><small class:lacks>{lacks ? "Needs the game's telemetry" : p.when}</small></span>
              </button>
              <Switch label="{p.name} over the game" checked={on} onchange={(v) => void apply(turn(p.id, v, settings))} />
            </div>
          {/each}
        {/each}
      </nav>

      <div class="middle">
        <SetupBar {ship} options={setups} onpick={(s) => ((asked = s), (error = ""))} onerror={(m) => (error = m)} />
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        <Pictures
          piece={picked}
          {settings}
          saved={places}
          picture={pictureOf(overlayPictures.all, ship)}
          bind:moment
          onpick={pickSpot}
          onplace={(id, at) => place(id, { at, size: places[id]?.size ?? "normal" })}
        />
      </div>

      <aside aria-label={piece.name}>
        {#if piece.facts.length}
          <section>
            <h3>What it shows</h3>
            <div class="box">
              {#each piece.facts as f (f.id)}
                {@render toggle(f.label, shows(picked, f.id, settings), (v) => showFact(f.id, v))}
              {/each}
            </div>
          </section>
        {/if}

        {#if voice}
          <section>
            <h3>Voice</h3>
            <div class="box">
              {@render toggle("Say it too", voice.on, (on) => say({ on }), "Also while the overlay is off")}
              <div class="row">
                <Slider class="flex-1" label="Volume" min={10} max={100} step={5} value={voice.volume} text={(v) => `${v}%`} onsettle={(volume) => say({ volume })} />
                <Button variant="secondary" disabled={playing} onclick={hear}>Hear it</Button>
              </div>
            </div>
          </section>
        {/if}

        <section>
          <h3>Size</h3>
          <Segmented label="Size" options={SIZES} value={at?.size ?? "normal"} onchange={(v) => void place(spot, { at: at?.at ?? null, size: v as OverlaySize })} />
        </section>

        <section>
          <h3>Place</h3>
          <div class="box">
            <div class="row place">
              <small>{isWarning(picked) ? "All warnings share one place and size. " : ""}Drag it in the picture, or click it and use the arrow keys.</small>
              {#if ship === null}
                <Button variant="secondary" disabled={!at?.at} onclick={() => void place(spot, { at: null, size: at?.size ?? "normal" })}>Put it back</Button>
              {/if}
            </div>
            {#if ship !== null}
              <div class="row">
                <span>
                  <b>{own ? "Its own in this ship" : "As in every ship"}</b>
                  <small>{own ? `Place and size, in the ${shipName(ship, shipsStore.ships)}` : "Until you move it or change its size here"}</small>
                </span>
                {#if own}<Button variant="secondary" onclick={() => void place(spot, null)}>As in every ship</Button>{/if}
              </div>
              {#if !telemetry}
                <div class="row">
                  <span><b>The game's telemetry</b><small class="lacks">Without it, the overlay can't tell which ship you are in</small></span>
                  <Button variant="secondary" onclick={() => void apply({ telemetry_enabled: true })}>Turn on</Button>
                </div>
              {/if}
            {/if}
          </div>
        </section>

        <section>
          <h3>What it needs</h3>
          <div class="box">
            <div class="row">
              <span>
                <b>The game's telemetry</b>
                {#if mining && !telemetry}<small>Without it, it reads in every vehicle</small>{/if}
              </span>
              {#if telemetry}<span class="ok">On</span>{:else}<Button variant="secondary" onclick={() => void apply({ telemetry_enabled: true })}>Turn on</Button>{/if}
            </div>
            {#if mining}
              {#if telemetry}
                {@render toggle("Only in mining ships", settings.overlay_mining.ships_only, (v) => void apply({ overlay_mining: { ...settings.overlay_mining, ships_only: v } }))}
              {/if}
              <div class="row">
                <span>
                  <b>Your Calculator loadout</b>
                  <small class:lacks={!lasers}>{!lasers ? "No laser in it" : based || (lasers === 1 ? "1 laser" : `${lasers} lasers`)}</small>
                </span>
                <Button variant="secondary" href="/mining">Change</Button>
              </div>
              {#if status?.problem}
                <div class="row"><span><b>Can't read scans</b><small class="lacks">{status.problem}</small></span></div>
              {/if}
            {:else if picked === "course" || picked === "brake" || picked === "down"}
              <div class="row"><b>A target on the Map</b><Button variant="secondary" href="/map">Open the Map</Button></div>
            {/if}
            {#if telemetry && (picked === "course" || picked === "pull" || picked === "brake" || picked === "down")}
              <div class="row">
                <span>
                  <b>Exact position off the screen</b>
                  <small>With <code>r_DisplayInfo 1</code> on in the game's console. It looks at the top right corner about once a second and keeps no picture.</small>
                </span>
                <Switch label="Read the position off the screen" checked={settings.nav_display} onchange={(v) => void apply({ nav_display: v })} />
              </div>
            {/if}
          </div>
          {#if HOW[picked]}<p>{HOW[picked]}</p>{/if}
          {#if mining}{#each checked as line (line)}<p>{line}</p>{/each}{/if}
        </section>

        {#if import.meta.env.DEV}
          <section>
            <h3>Debug, dev builds</h3>
            <div class="box">
              <Select
                label="Where it shows"
                options={MODES}
                value={settings.overlay_debug.mode}
                onchange={(v) => void apply({ overlay_debug: { ...settings.overlay_debug, mode: v as OverlayDebugMode } })}
              />
              {#if settings.overlay_debug.mode === "follow"}
                <input
                  class="input"
                  aria-label="Program"
                  placeholder="notepad.exe"
                  bind:value={exe}
                  onchange={() => void apply({ overlay_debug: { ...settings.overlay_debug, exe: exe.trim() } })}
                />
              {/if}
              {#if status && status.reads.panels > 0}
                <div class="row">
                  <span><b>{status.reads.confirmed} of {status.reads.panels} scans confirmed</b><small>{status.reads.kept} kept to label</small></span>
                  <Button variant="secondary" disabled={!status.reads.kept} onclick={() => void commands.overlayCapturesReveal()}>Open them</Button>
                </div>
              {/if}
              {#if status?.recording}<small>Recording every read to {status.recording}</small>{/if}
            </div>
          </section>
        {/if}
      </aside>
    </div>
  </div>
{/if}

<style>
  .all {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-weight: 600;
    white-space: nowrap;
  }
  .all.light {
    margin-right: 8px;
    font-weight: 400;
    color: var(--text-dim);
  }
  .page {
    height: calc(100% - var(--bar) - 8px);
    min-height: 0;
    container-type: size;
  }
  .cols {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(250px, 330px) minmax(0, 1fr) minmax(280px, 360px);
    gap: 32px;
    height: 100%;
  }
  nav,
  aside {
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .middle {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
    padding-top: 8px;
  }
  h3 {
    margin: 0;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  nav h3 {
    padding: 16px 0 8px;
  }
  nav h3:first-child {
    padding-top: 8px;
  }
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    padding-right: 14px;
    border-radius: var(--radius-lg);
  }
  .item:hover {
    background: var(--secondary);
  }
  .item.picked {
    background: var(--accent);
  }
  .item button:not([role]) {
    all: unset;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    padding: 9px 12px 9px 14px;
    border-radius: var(--radius-lg);
    cursor: pointer;
  }
  .item button:not([role]):focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .item.off button:not([role]) {
    opacity: 0.55;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--hue) 14%, transparent);
    color: var(--hue);
  }
  b {
    display: block;
    font-weight: 500;
    color: var(--text-strong);
  }
  small {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  small.lacks {
    color: var(--warning-text);
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 22px;
    padding: 8px 0 24px;
  }
  .box {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 10px;
    padding: 14px;
    border-radius: var(--radius-lg);
    background: var(--card);
  }
  section > :global([role="radiogroup"]),
  section > :global([role="group"]) {
    margin-top: 10px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .row > :global(:last-child:not(:first-child)) {
    flex: none;
  }
  .place small {
    font-size: 0.8125rem;
  }
  .ok {
    color: var(--success-text);
  }
  p {
    margin: 10px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  /* Over the picture: nothing moves for it. */
  p.error {
    position: absolute;
    z-index: 1;
    top: 56px;
    left: 8px;
    margin: 0;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg) 90%, transparent);
    color: var(--destructive-text);
  }
  /* A narrower window: the settings stand under the pictures, and it scrolls. */
  @container (max-width: 1180px) {
    .cols {
      grid-template: max-content max-content / minmax(240px, 280px) minmax(0, 1fr);
      gap: 0 24px;
      overflow-y: auto;
    }
    nav {
      grid-row: 1 / 3;
      overflow: visible;
    }
    aside {
      overflow: visible;
      padding-top: 22px;
    }
  }
</style>
