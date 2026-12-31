<script lang="ts">
  // Text Patching's pill on Home's Game status card: the install's patch
  // state, or the work in flight for it, as one pill like the
  // card's other checks. Off-channels say so quietly.
  import { type Tone } from "@veelume/ui";
  import Pill from "$lib/components/Pill.svelte";
  import { onDestroy, onMount } from "svelte";
  import type { InstallStatusProps } from "../types";
  import { langpatchStore, watchLangpatch } from "$lib/state/langpatch.svelte";
  import { activityFor, activityLabel } from "$lib/state/activities.svelte";

  let { channelKey }: InstallStatusProps = $props();

  // The page's badge labels (status.ts) read in a table column under
  // "Text"; a pill stands alone, so it names its subject.
  const PILLS: Record<string, { text: string; tone: Tone; tip?: string }> = {
    "up-to-date": { text: "Text patched", tone: "success" },
    stale: { text: "Text re-patch pending", tone: "warning" },
    foreign: { text: "Text patch paused", tone: "warning", tip: "Another tool changed the game's text" },
    unpatched: { text: "Text not patched", tone: "neutral" },
  };

  const install = $derived(langpatchStore.overview?.installs.find((i) => i.channel_key === channelKey));
  // Same precedence as the Text Patching page: live work beats the stored state.
  const work = $derived(
    install?.selected
      ? (activityFor("langpatch", channelKey) ??
          (install.state === "stale" ? activityFor("data-load", channelKey) : undefined))
      : undefined,
  );
  const pill = $derived(install ? (PILLS[install.state] ?? { text: `Text: ${install.state}`, tone: "neutral" as const, tip: undefined }) : null);

  let stop: (() => void) | undefined;
  onMount(() => (stop = watchLangpatch()));
  onDestroy(() => stop?.());
</script>

<!-- The overview's first read can take seconds while a startup reconcile
     runs; later visits render the cached one at once (frontend rule 2). -->
{#if install}
  {#if !install.selected}
    <Pill dot label="Text patching off" />
  {:else if work}
    <Pill dot label={activityLabel(work)} tone="primary" />
  {:else if pill}
    <Pill dot label={pill.text} tone={pill.tone} tip={pill.tip} />
  {/if}
{/if}
