<script lang="ts">
  // The dev tracker's block under an install on Home's Game status card:
  // what the hotfix this install runs changed, from Hotfix Central — the
  // part many players never find. Only for an install whose build a
  // hotfix entry names; nothing otherwise (or while the tracker is off).
  import { onDestroy, onMount } from "svelte";
  import { ExternalLink } from "lucide-svelte";
  import type { InstallStatusProps } from "../types";
  import { scStore } from "$lib/state/sc.svelte";
  import { devtrackerStore, openHotfixCentral, watchDevtracker } from "$lib/state/devtracker.svelte";
  import { installChangelist } from "$lib/home/version";
  import { shortDate } from "$lib/components/patchnotes/format";
  import { hotfixFor } from "./cycle";

  let { channelKey }: InstallStatusProps = $props();

  const install = $derived(scStore.status?.installs.find((i) => i.channel.toLowerCase() === channelKey));
  const build = $derived(install ? installChangelist(install.version) : null);
  const entry = $derived(hotfixFor(devtrackerStore.overview?.hotfix ?? null, build));

  let stop: (() => void) | undefined;
  onMount(() => (stop = watchDevtracker()));
  onDestroy(() => stop?.());
</script>

{#if entry && entry.items.length}
  <div class="hotfix">
    <div class="head">
      <span class="title">What hotfix {build} changed</span>
      {#if entry.date}<span class="date">{shortDate(entry.date)}</span>{/if}
      <button type="button" class="link" onclick={() => void openHotfixCentral()}>
        All {entry.items.length} on Hotfix Central <ExternalLink size={12} />
      </button>
    </div>
    <ul>
      {#each entry.items as item, i (i)}<li data-tip={item}>{item}</li>{/each}
    </ul>
  </div>
{/if}

<style>
  .hotfix {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--hue-hotfix) 7%, color-mix(in srgb, var(--bg-sunk) 75%, transparent));
    border: 1px solid color-mix(in srgb, var(--hue-hotfix) 22%, transparent);
    backdrop-filter: blur(4px);
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }
  .title {
    font-size: var(--text-small);
    font-weight: var(--weight-semibold);
    color: color-mix(in srgb, var(--hue-hotfix) 80%, var(--text));
  }
  .date {
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .link {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--text-small);
    color: var(--primary-text);
  }
  .link:hover {
    text-decoration: underline;
  }
  /* As many lines as there is room for, and only whole ones: the rest wraps
     into a second column, out of sight. */
  ul {
    display: flex;
    flex-flow: column wrap;
    min-height: 0;
    overflow: hidden;
    margin: 0;
    padding: 0;
    list-style: none;
    color: var(--text-dim);
  }
  li {
    width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    line-height: 1.5;
  }
  /* Not room for the heading and one line. */
  @container (height < 72px) {
    .hotfix {
      display: none;
    }
  }
</style>
