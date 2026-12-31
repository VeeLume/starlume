<script lang="ts">
  // Settings → Game data: everything about where catalog data comes from —
  // the installs and their cached build, the startup warm, the build archive
  // (raw snapshots kept across patches for "what changed") and its
  // retention. The average user never needs this page: the startup warm and
  // the post-patch re-cook keep the catalogs current on their own.
  // Last, the running game's local telemetry stream: its opt-in, where the
  // connection stands, and the variable install that makes the game serve it.
  import { onMount } from "svelte";
  import { Button, ConfirmDialog, NumberInput, Settings, Switch } from "@veelume/ui";
  import { settingsStore, applySettings, loadSettings } from "$lib/state/settings.svelte";
  import {
    dataStore,
    deleteBuild,
    loadBuilds,
    loadStatus,
    startLoad,
    wipe,
  } from "$lib/state/data.svelte";
  import { activityFor, activityLabel } from "$lib/state/activities.svelte";
  import {
    installTelemetryCfg,
    installTelemetryEnv,
    loadTelemetryChannels,
    telemetryStore,
    uninstallTelemetryCfg,
    uninstallTelemetryEnv,
    watchTelemetry,
  } from "$lib/state/telemetry.svelte";
  import { commands, type CaptureUsage, type TelemetryChannelView } from "$lib/bindings";

  const settings = $derived(settingsStore.current);
  let error = $state("");
  let confirmWipeAll = $state(false);
  /** The archived build awaiting delete confirmation. */
  let confirmDelete = $state<{ key: string; version: string } | null>(null);

  onMount(() => {
    void loadSettings();
    void loadStatus();
    void loadBuilds();
    void loadCaptures();
    void loadTelemetryChannels();
    return watchTelemetry();
  });

  // Session captures: what they take now (a directory walk Rust-side).
  let captures = $state<CaptureUsage | null>(null);
  async function loadCaptures() {
    captures = await commands.sessionCaptureUsage();
  }
  function setCaptureBudget(next: number | null) {
    if (next == null || !Number.isFinite(next)) return;
    const mb = Math.max(50, Math.round(next));
    if (mb !== settings?.session_capture_budget_mb)
      void apply({ session_capture_budget_mb: mb }).then(loadCaptures);
  }
  async function revealCaptures() {
    const r = await commands.sessionCaptureReveal();
    if (r.status === "error") error = r.error.message;
  }

  // The connection in plain words. "no_stream" covers two cases the port
  // cannot tell apart: the game is still starting, or it runs without what
  // switches the stream on (the variable for 4.10, the user.cfg lines for
  // 5.0).
  const telemetryStatus = $derived(
    {
      off: "Off.",
      waiting_for_game: "Waiting for the game to start.",
      no_stream:
        "The game is running but not sending telemetry. It starts sending once it has loaded. If this stays, the game was started without what switches it on: the environment variable below for 4.10, the user.cfg lines below for 5.0.",
      stream_off:
        "The game is running but its telemetry is switched off in user.cfg. Add the lines for this channel below, then restart the game.",
      needs_passphrase:
        "The game asks for a passphrase and Starlume has none that fits. The game saves one when it starts with the user.cfg lines in. If this stays, restart the game.",
      connected: "Connected: the game is sending telemetry.",
    }[telemetryStore.status],
  );

  // What was last read, as proof the stream works (no consumer shows it yet).
  const telemetryRead = $derived.by(() => {
    const snap = telemetryStore.snapshot;
    if (!snap) return "";
    const parts: string[] = [];
    if (snap.balance != null) {
      parts.push(`${new Intl.NumberFormat().format(snap.balance)} aUEC`);
    }
    if (snap.vehicle) parts.push(snap.vehicle.class_name);
    return parts.join(" · ");
  });

  const telemetryEnvHint = $derived(
    {
      installed:
        "Installed. GRPC_CLIENT_SERVER_ENABLED=true is set for your Windows user, so 4.10 sends telemetry however you start the launcher. 5.0 needs the user.cfg lines below instead. The variable stays set while the switch above is off; Remove deletes it again.",
      set_elsewhere:
        "GRPC_CLIENT_SERVER_ENABLED=true is already set for your Windows user, not by Starlume. That is all 4.10 needs; 5.0 needs the user.cfg lines below instead. Starlume leaves the variable alone.",
      not_installed:
        "Star Citizen 4.10 only sends telemetry when the launcher starts with GRPC_CLIENT_SERVER_ENABLED=true. Install sets that as an environment variable for your Windows user (not system-wide, no administrator rights). Without it, start the launcher from Starlume's Home page. 5.0 needs the user.cfg lines below instead.",
    }[telemetryStore.env ?? "not_installed"],
  );

  // Per channel: the two user.cfg lines a 5.0 game needs, and whether the
  // game has saved its passphrase yet (it does on its first start with them).
  function cfgHint(c: TelemetryChannelView): string {
    const startOnce =
      " Start the game once: on that start it saves the passphrase Starlume needs to read it.";
    if (c.cfg === "installed")
      return (
        `Starlume added two lines to user.cfg in the ${c.channel} folder that tell 5.0 to send telemetry. Remove takes out only what Starlume wrote. A change takes effect when the game next starts.` +
        (c.passphrase ? "" : startOnce)
      );
    if (c.cfg === "set_elsewhere")
      return (
        `The user.cfg in the ${c.channel} folder already tells 5.0 to send telemetry, not set by Starlume. Starlume leaves it alone.` +
        (c.passphrase ? "" : startOnce)
      );
    return `From 5.0 on, the game sends telemetry only with two lines in user.cfg in the ${c.channel} folder. Add writes them and keeps your other settings. Restart the game for it to take effect.`;
  }

  let cfgBusy = $state<string | null>(null);
  async function changeCfg(channelKey: string, step: (key: string) => Promise<void>) {
    cfgBusy = channelKey;
    await step(channelKey);
    cfgBusy = null;
  }

  let envBusy = $state(false);
  /** A launcher that already runs keeps its old environment. */
  let envChanged = $state(false);
  async function changeEnv(step: () => Promise<void>) {
    envBusy = true;
    await step();
    envBusy = false;
    envChanged = !telemetryStore.error;
  }

  async function apply(patch: Parameters<typeof applySettings>[0]) {
    error = "";
    const err = await applySettings(patch);
    if (err) error = err.message;
  }

  async function load(channel: string) {
    await startLoad(channel);
    await loadBuilds();
  }

  const tierNote = (tier: string) =>
    tier === "processed"
      ? "Cached — loads in about a second"
      : tier === "extract"
        ? "Snapshot only — about 20 s to rebuild"
        : "Not cached — the first load parses the game files";

  // Whole releases, at least one; an empty or invalid entry keeps the
  // current value (the input re-renders it on blur).
  function setReleases(next: number | null) {
    if (next == null || !Number.isFinite(next)) return;
    const releases = Math.max(1, Math.round(next));
    if (releases !== settings?.archive_releases) void apply({ archive_releases: releases });
  }

  // Whole megabytes for builds; a capture of a short session is well under
  // one, so small sizes keep a decimal or say kilobytes.
  const megabytes = (bytes: number) => {
    if (bytes < 1048576) return `${new Intl.NumberFormat().format(Math.ceil(bytes / 1024))} KB`;
    const mb = bytes / 1048576;
    return `${new Intl.NumberFormat(undefined, { maximumFractionDigits: mb < 10 ? 1 : 0 }).format(mb)} MB`;
  };

  const totalBytes = $derived(dataStore.builds.reduce((sum, b) => sum + b.bytes, 0));
</script>

<Settings.Page title="Game data">
  <Settings.Section title="Installs">
    {#each dataStore.statuses as status (status.channel)}
      {@const work = activityFor("data-load", status.channel)}
      <Settings.Row
        label={status.is_default ? `${status.channel} (default)` : status.channel}
        hint={status.loaded
          ? `${status.version} · ${status.item_count} items, ${status.mission_count} missions`
          : status.version}
      >
        <span class="flex flex-wrap items-center justify-end gap-2">
          {#if work}
            <span class="activity-note">⟳ {activityLabel(work)}</span>
          {:else if dataStore.starting[status.channel]}
            <span class="activity-note">Starting…</span>
          {:else}
            <span class="tier-note">{tierNote(status.predicted_tier)}</span>
            <Button variant="secondary" onclick={() => void load(status.channel)}>
              {status.loaded ? "Reload" : "Load"}
            </Button>
            {#if status.predicted_tier !== "live"}
              <Button variant="ghost" onclick={() => void wipe(status.channel)}>Wipe</Button>
            {/if}
          {/if}
        </span>
      </Settings.Row>
    {:else}
      <p class="dim empty">
        {dataStore.statusLoaded
          ? "No Star Citizen installation found — installs are found through the RSI Launcher."
          : "Scanning installs…"}
      </p>
    {/each}
    {#if settings}
      <Settings.Row
        label="Load game data at startup"
        hint="Prepares the newest Live build in the background. Local only; the slow parse runs once per game patch."
      >
        <Switch
          label="Load game data at startup"
          checked={settings.auto_load_game_data}
          onchange={(v) => apply({ auto_load_game_data: v })}
        />
      </Settings.Row>
    {/if}
  </Settings.Section>

  {#if settings}
    <Settings.Section title="Build archive">
      <Settings.Row
        label="Releases to keep"
        hint="When a patch replaces a build, its raw snapshot (about 35 MB) is kept so changes between patches can be compared."
      >
        <NumberInput
          value={settings.archive_releases}
          onchange={setReleases}
          format={{ maximumFractionDigits: 0 }}
          class="w-20"
        />
      </Settings.Row>
      <Settings.Row
        label="Every build of a release"
        hint="Also keep earlier builds of the same release — PTU waves and hotfixes — not only the newest."
      >
        <Switch
          label="Every build of a release"
          checked={settings.archive_all_builds}
          onchange={(v) => apply({ archive_all_builds: v })}
        />
      </Settings.Row>
      <Settings.Row
        label="PTU and Tech Preview builds"
        hint="Archive test-channel builds too. Off: Live and Hotfix builds only."
      >
        <Switch
          label="PTU and Tech Preview builds"
          checked={settings.archive_test_channels}
          onchange={(v) => apply({ archive_test_channels: v })}
        />
      </Settings.Row>
    </Settings.Section>
  {/if}

  <Settings.Section title="Cached builds">
    {#each dataStore.builds as build (build.key)}
      <Settings.Row
        label={build.version}
        hint={`${build.channels.join(", ")} · ${build.current ? "installed" : "archived"}`}
      >
        <span class="flex items-center justify-end gap-2">
          <span class="tier-note">{megabytes(build.bytes)}</span>
          <!-- Installed builds are wiped from their install row above. -->
          {#if !build.current}
            <Button
              variant="ghost"
              onclick={() => (confirmDelete = { key: build.key, version: build.version })}
            >
              Delete
            </Button>
          {/if}
        </span>
      </Settings.Row>
    {:else}
      <p class="dim empty">
        {dataStore.buildsLoaded ? "Nothing cached yet." : "Reading the cache…"}
      </p>
    {/each}
    <Settings.Row
      label="Clear the cache"
      hint={`${megabytes(totalBytes)} in total. Deletes every cached build, the archive included; the next load parses the game files again.`}
    >
      <Button variant="secondary" onclick={() => (confirmWipeAll = true)}>Clear</Button>
    </Settings.Row>
  </Settings.Section>

  {#if settings}
    <Settings.Section title="Game log">
      <Settings.Row
        label="Follow the game's log"
        hint="The game writes what happens in a session to Game.log in its install folder: the shard you joined, where you are, contracts, purchases, refinery orders. Starlume reads that file on this PC only; nothing is sent anywhere, so it works with online features off. While the game is closed it only checks whether the file changed."
      >
        <Switch
          label="Follow the game's log"
          checked={settings.gamelog_enabled}
          onchange={(v) => apply({ gamelog_enabled: v })}
        />
      </Settings.Row>
    </Settings.Section>
  {/if}

  {#if settings}
    <Settings.Section title="Live telemetry">
      <Settings.Row
        label="Read the game's telemetry"
        hint="The running game can report your ship, your vitals and your aUEC balance to programs on this PC. Starlume reads it from this PC only (127.0.0.1); nothing is sent anywhere, so it works with online features off. Turning this off stops Starlume reading; it does not remove an installed variable or user.cfg lines (Remove below does), and a launcher already started from Starlume keeps the variable until it exits."
      >
        <Switch
          label="Read the game's telemetry"
          checked={settings.telemetry_enabled}
          onchange={(v) => apply({ telemetry_enabled: v })}
        />
      </Settings.Row>
      {#if settings.telemetry_enabled}
        <Settings.Row label="Status" hint={telemetryStatus}>
          <span class="tier-note">{telemetryRead}</span>
        </Settings.Row>
      {/if}
      <!-- Shown with the opt-in off too once installed: it must stay removable. -->
      {#if telemetryStore.env && (settings.telemetry_enabled || telemetryStore.env === "installed")}
        <Settings.Row label="Environment variable (4.10)" hint={telemetryEnvHint}>
          {#if telemetryStore.env === "installed"}
            <Button
              variant="secondary"
              disabled={envBusy}
              onclick={() => void changeEnv(uninstallTelemetryEnv)}
            >
              Remove
            </Button>
          {:else if telemetryStore.env === "not_installed"}
            <Button
              variant="secondary"
              disabled={envBusy}
              onclick={() => void changeEnv(installTelemetryEnv)}
            >
              Install
            </Button>
          {:else}
            <span class="tier-note">Already set</span>
          {/if}
        </Settings.Row>
        {#if envChanged}
          <p class="dim empty">
            A launcher that is already running keeps what it started with, also one started
            from Starlume: quit it from its tray icon and start it again for this to take effect.
          </p>
        {/if}
      {/if}
      <!-- 5.0: one row per installed channel. Shown with the opt-in off too
           once Starlume wrote the lines: they must stay removable. -->
      {#each telemetryStore.channels ?? [] as c (c.channel_key)}
        {#if settings.telemetry_enabled || c.cfg === "installed"}
          <Settings.Row label={`${c.channel} user.cfg (5.0)`} hint={cfgHint(c)}>
            <span class="flex items-center justify-end gap-2">
              {#if c.cfg !== "not_installed" && !c.passphrase}
                <span class="tier-note">Start the game once</span>
              {/if}
              {#if c.cfg === "installed"}
                <Button
                  variant="secondary"
                  disabled={cfgBusy !== null}
                  onclick={() => void changeCfg(c.channel_key, uninstallTelemetryCfg)}
                >
                  Remove
                </Button>
              {:else if c.cfg === "not_installed"}
                <Button
                  variant="secondary"
                  disabled={cfgBusy !== null}
                  onclick={() => void changeCfg(c.channel_key, installTelemetryCfg)}
                >
                  Add
                </Button>
              {:else if c.passphrase}
                <span class="tier-note">Already set</span>
              {/if}
            </span>
          </Settings.Row>
        {/if}
      {/each}
    </Settings.Section>
  {/if}

  {#if settings && settings.enabled_modules.includes("session")}
    <Settings.Section title="Session captures">
      <Settings.Row
        label="Capture full sessions"
        hint="Keep everything the game reported during each session: every telemetry frame and the session's Game.log, compressed, beside the session on this PC. About 3 MB an hour of play. For looking into what the game sends; nothing is sent anywhere."
      >
        <Switch
          label="Capture full sessions"
          checked={settings.session_capture}
          onchange={(v) => apply({ session_capture: v }).then(loadCaptures)}
        />
      </Settings.Row>
      <Settings.Row label="Space for captures, MB" hint="When all captures together pass this, the oldest are deleted. A capture also goes when its session leaves the Session Log's history.">
        <NumberInput
          value={settings.session_capture_budget_mb ?? 500}
          onchange={setCaptureBudget}
          format={{ maximumFractionDigits: 0 }}
          class="w-24"
        />
      </Settings.Row>
      {#if captures && (captures.sessions > 0 || captures.recording)}
        <Settings.Row
          label={`${captures.sessions} ${captures.sessions === 1 ? "session" : "sessions"} captured`}
          hint={`${megabytes(captures.bytes)} on disk${captures.recording ? ", recording now" : ""}.`}
        >
          <Button variant="secondary" onclick={revealCaptures}>Open folder</Button>
        </Settings.Row>
      {/if}
    </Settings.Section>
  {/if}

  {#if error || dataStore.error || telemetryStore.error}
    <p class="text-sm text-destructive">{error || dataStore.error || telemetryStore.error}</p>
  {/if}
</Settings.Page>

<ConfirmDialog
  open={confirmWipeAll}
  title="Clear the game-data cache?"
  description="Every cached build and the whole archive are deleted. Archived builds cannot be recovered — the game no longer has them."
  confirmLabel="Clear cache"
  destructive
  onclose={() => (confirmWipeAll = false)}
  onconfirm={async () => {
    await wipe(null);
    confirmWipeAll = false;
  }}
/>

<ConfirmDialog
  open={confirmDelete !== null}
  title={`Delete ${confirmDelete?.version ?? "this build"}?`}
  description="The archived snapshot is deleted. It cannot be recovered — the game no longer has this build — so changes against it can no longer be compared."
  confirmLabel="Delete build"
  destructive
  onclose={() => (confirmDelete = null)}
  onconfirm={async () => {
    if (confirmDelete) await deleteBuild(confirmDelete.key);
    confirmDelete = null;
  }}
/>

<style>
  .empty {
    font-size: 0.85rem;
    padding: 8px 0;
  }
  .tier-note {
    font-size: 0.78rem;
    color: var(--text-dim);
  }
</style>
