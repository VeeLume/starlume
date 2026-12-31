<script module lang="ts">
  import Self from "./GameStatusCard.svelte";
  export { card };
</script>

<script lang="ts">
  // Home's "can I play?" hero (a frameless card): one row per installed
  // channel over the LIVE patch-note image — the channel in its hue, the
  // version large (the first row also names the patch), and the checks as
  // pills: game data ready, where the version stands against the LIVE notes,
  // and each enabled module's decoration (Text Patching's state, what a
  // hotfix changed).
  // The footer holds "Open launcher" beside Patch notes (the launcher
  // can't be told to press Play — launcher.rs — and picks the channel
  // itself), or "Running" while the game runs; an install whose build the
  // launcher's library has moved past gets an "Update in launcher" pill.
  // Reads stores only; fetches nothing itself.
  import Pill from "$lib/components/Pill.svelte";
  import { onDestroy, onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { Button } from "@veelume/ui";
  import { ExternalLink, Play } from "lucide-svelte";
  import { launcherStore, libraryLabel, loadLauncher, openLauncher } from "$lib/state/launcher.svelte";
  import { scStore } from "$lib/state/sc.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { activityFor, activityLabel } from "$lib/state/activities.svelte";
  import { installStatuses } from "$lib/home/installStatus";
  import { openPatchNote, patchNotesStore, watchPatchNotes } from "$lib/state/patchnotes.svelte";
  import { installChangelist, installVersion, upToDate, type UpToDate } from "$lib/home/version";
  import { channelHue, channelTone } from "$lib/channels";

  const installs = $derived(scStore.status?.installs ?? []);
  const decorations = $derived(installStatuses(settingsStore.current?.enabled_modules ?? []));
  const latest = $derived(patchNotesStore.latestLive);
  const image = $derived(latest?.image ? convertFileSrc(latest.image) : null);

  const rows = $derived(
    installs.map((install) => {
      const key = install.channel.toLowerCase();
      const data = dataStore.statuses.find((s) => s.channel.toLowerCase() === key);
      return {
        key,
        channel: install.channel.toUpperCase(),
        version: installVersion(install.version),
        label: install.version,
        build: installChangelist(install.version),
        ready: data ? data.loaded || data.predicted_tier === "processed" : null,
        // Only LIVE compares with the LIVE notes.
        patch:
          key === "live" && latest?.version
            ? upToDate(install.version, latest.version)
            : null,
      };
    }),
  );

  const patchText = (s: UpToDate): string =>
    s === "current"
      ? "Up to date"
      : s === "behind"
        ? `${latest?.version} is out`
        : `Newer than the notes (${latest?.version})`;

  // The launcher state changes outside Starlume: re-read on focus (frontend
  // rule 5) and after opening it.
  const refreshLauncher = () => void loadLauncher();
  let stop: (() => void) | undefined;
  onMount(() => {
    stop = watchPatchNotes();
    refreshLauncher();
    window.addEventListener("focus", refreshLauncher);
  });
  onDestroy(() => {
    stop?.();
    window.removeEventListener("focus", refreshLauncher);
  });
  async function launch() {
    await openLauncher();
    setTimeout(refreshLauncher, 4000);
  }
  const updateNeeded = (channel: string, version: string) => {
    const label = libraryLabel(launcherStore.library, channel);
    return typeof label === "string" && label.toLowerCase() !== version.toLowerCase();
  };
</script>

{#snippet card()}<Self />{/snippet}

<section class="status" class:with-image={!!image}>
  {#if image}<img class="backdrop" src={image} alt="" />{/if}
  <div class="body">
    {#if !scStore.loaded}
      <p class="dim">Looking for Star Citizen…</p>
    {:else if rows.length === 0}
      <p class="dim">
        No Star Citizen installation found. Install it through the RSI launcher, then run setup again
        (Settings → Re-run setup) if Starlume still doesn't see it.
      </p>
    {/if}

    {#each rows as row, i (row.key)}
      {@const work = activityFor("data-load", row.key)}
      <div class="install" class:primary={i === 0} style:--hue={channelHue(row.key)}>
        <div class="line">
          <Pill label={row.channel} tone={channelTone(row.key)} />
          <span class="version">{row.version}</span>
          {#if row.key === "live" && latest?.name && row.patch !== "behind"}
            <span class="name">{latest.name}</span>
          {/if}
          {#if row.build}<span class="build">build {row.build}</span>{/if}
        </div>
        <div class="pills">
          {#if work}
            <Pill dot label={activityLabel(work)} tone="primary" />
          {:else if row.ready != null}
            <Pill dot label={row.ready ? "Game data ready" : "Game data not prepared yet"} tone={row.ready ? "success" : "neutral"} />
          {/if}
          <!-- The launcher knows of newer builds; the notes only of versions. -->
          {#if row.patch && !(row.patch === "current" && updateNeeded(row.key, row.label))}
            <Pill
              dot
              label={patchText(row.patch)}
              tone={row.patch === "current" ? "success" : row.patch === "behind" ? "warning" : "neutral"}
            />
          {/if}
          {#each decorations as d (d.key)}
            {#if d.component}<d.component channelKey={row.key} />{/if}
          {/each}
          {#if updateNeeded(row.key, row.label)}
            <Pill dot label="Update in launcher" tone="warning" tip="The launcher has a newer build for this channel" />
          {/if}
        </div>
      </div>
    {/each}

    <div class="details">
      {#each rows as row (row.key)}
        {#each decorations as d (d.key)}
          {#if d.detail}<d.detail channelKey={row.key} />{/if}
        {/each}
      {/each}
    </div>

    {#if launcherStore.error}<p class="error">{launcherStore.error}</p>{/if}
    {#if launcherStore.status?.launcher_found || latest}
      <div class="footer">
        {#if launcherStore.status?.game_running}
          <Pill dot label="Star Citizen is running" tone="success" />
        {:else if launcherStore.status?.launcher_found}
          <Button onclick={launch} title="Start the RSI launcher (or bring it forward), then press Play there">
            <Play size={14} /> Open launcher
          </Button>
        {/if}
        {#if latest}
          <Button variant="secondary" onclick={() => void openPatchNote(latest.article_url)}>
            Patch notes <ExternalLink size={14} />
          </Button>
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .status {
    --hue: var(--hue-live);
    container-type: inline-size;
    position: relative;
    overflow: hidden;
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    border: 1px solid color-mix(in srgb, var(--hue) 30%, var(--border));
  }
  .backdrop {
    position: absolute;
    inset: 0 0 0 auto;
    width: 62%;
    height: 100%;
    object-fit: cover;
  }
  .with-image::after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(
      90deg,
      color-mix(in srgb, var(--hue) 10%, var(--bg-raised)) 38%,
      color-mix(in srgb, var(--bg-raised) 70%, transparent) 62%,
      transparent
    );
  }
  .body {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    padding: 12px 16px;
  }
  /* The room the rest leaves, and no height of its own: a card one row high
     would stretch its row, and every card in it. In front of the plain part,
     so the picture beside it stays free. */
  .details {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    max-width: min(620px, 60%);
    margin-bottom: -10px;
    padding-bottom: 10px;
    overflow: hidden;
    container-type: size;
  }
  .details:not(:has(*)) {
    display: none;
  }
  .install {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .install + .install {
    padding-top: 10px;
    border-top: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
  }
  .footer {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .line {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 6px 14px;
  }
  .version {
    font-family: var(--font-display);
    font-weight: var(--weight-bold);
    font-size: 1.5rem;
    line-height: 1;
    color: color-mix(in srgb, var(--hue) 55%, var(--text-strong));
  }
  .primary .version {
    font-size: 2.4rem;
  }
  .name {
    font-weight: var(--weight-semibold);
    font-size: 1.05rem;
    color: var(--text-strong);
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
  }
  .build {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  @container (width < 640px) {
    .details {
      max-width: none;
    }
    .backdrop {
      width: 100%;
      opacity: 0.3;
    }
  }
</style>
