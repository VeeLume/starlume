<script lang="ts">
  // The LIVE card: the newest release from RSI's patch notes — the
  // article's card image (downloaded Rust-side), version and name, the
  // headline items as tags, the facts as stat tiles, and the link to the
  // article.
  import { sentence } from "$lib/text";
  import { onDestroy, onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { Figure, Figures, Tag, Button } from "@veelume/ui";
  import { ExternalLink } from "lucide-svelte";
  import { openPatchNote, patchNotesStore, watchPatchNotes } from "$lib/state/patchnotes.svelte";
  import { activityFor, activityLabel } from "$lib/state/activities.svelte";
  import NowCard from "$lib/components/NowCard.svelte";
  import { highlightGroup, shortDate } from "./format";

  const overview = $derived(patchNotesStore.overview);
  const live = $derived(patchNotesStore.latestLive);
  const reading = $derived(activityFor("patch-notes", ""));
  const tags = $derived((live?.highlights ?? []).flatMap((h) => highlightGroup(h).items));
  const stats = $derived(
    live
      ? [
          ...(live.bug_fixes != null ? [{ value: String(live.bug_fixes), label: "fixes" }] : []),
          ...(live.known_issues != null ? [{ value: String(live.known_issues), label: "known issues" }] : []),
          ...live.build_info.map((b) => ({ value: b.value, label: b.label })),
          ...(live.changelist ? [{ value: live.changelist, label: "build" }] : []),
        ]
      : [],
  );

  // Subscribe itself (ref-counted), like every store surface: the card must
  // not depend on its page having loaded the store.
  let stop: (() => void) | undefined;
  onMount(() => (stop = watchPatchNotes()));
  onDestroy(() => stop?.());
</script>

{#if live}
  <NowCard
    channel="LIVE"
    size="wide"
    version={live.version ?? "?"}
    name={live.name ?? ""}
    date={shortDate(live.date, live.date_text)}
    image={live.image ? convertFileSrc(live.image) : null}
  >
    {#if tags.length}
      <div class="flex flex-wrap gap-1.5">{#each tags as t, i (i)}<Tag label={t} />{/each}</div>
    {/if}
    {#if stats.length}
      <Figures>
        {#each stats as s (s.label)}<Figure label={sentence(s.label)} value={String(s.value)} />{/each}
      </Figures>
    {/if}
    {#snippet action()}
      <Button variant="secondary" onclick={() => void openPatchNote(live.article_url)}>
        Read on RSI <ExternalLink size={14} />
      </Button>
    {/snippet}
  </NowCard>
{:else}
  <NowCard channel="LIVE" size="wide" version="—" muted>
    <p class="dim">
      {#if reading}
        ⟳ {activityLabel(reading)}
      {:else if overview && !overview.online}
        Online features are off, so Starlume doesn't read RSI's patch notes
        (<a href="/settings/online">Settings → Online</a>).
      {:else}
        Not read yet. The first check runs shortly after start.
      {/if}
    </p>
  </NowCard>
{/if}

<style>
  p {
    margin: 0;
  }
</style>
