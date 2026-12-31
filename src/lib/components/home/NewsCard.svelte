<script module lang="ts">
  import Self from "./NewsCard.svelte";
  export { card };
</script>

<script lang="ts">
  // News on Home: the newest comm-link with its image, then as many of the
  // next headlines as the card has room for, beside it in a wide card. Opens like the News page (videos on YouTube). Reads the
  // comm-links store; the refresh runs Rust-side.
  import { Card, ShortList } from "@veelume/ui";
  import Pill from "$lib/components/Pill.svelte";
  import { onDestroy, onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { CommLinkView } from "$lib/bindings";
  import { commLinksStore, openCommLink, watchCommLinks } from "$lib/state/commlinks.svelte";
  import { shortDate } from "$lib/components/patchnotes/format";
  import { postAge } from "$lib/modules/devtracker/time";

  const WEEK = 7 * 86400_000;
  const when = (c: CommLinkView) => (c.published_ms ? (Date.now() - c.published_ms < WEEK ? postAge(c.published_ms) : shortDate(new Date(c.published_ms).toISOString().slice(0, 10))) : "");
  const items = $derived(commLinksStore.overview?.items ?? []);
  const first = $derived(items[0] ?? null);
  const rows = $derived(
    items.slice(1, 12).map((c) => ({ key: String(c.id), title: c.title, trailing: when(c), link: c })),
  );
  const open = (c: CommLinkView) => void openCommLink(c.video_url ?? c.url);

  let stop: (() => void) | undefined;
  onMount(() => (stop = watchCommLinks()));
  onDestroy(() => stop?.());
</script>

{#snippet card()}<Self />{/snippet}

<Card flush>
  {#if first}
    <div class="news">
      <button type="button" class="lead" onclick={() => open(first)}>
        <span class="media">{#if first.image}<img src={convertFileSrc(first.image)} alt="" />{/if}</span>
        <span class="lead-text">
          <span class="lead-title">{first.title}</span>
          <span class="meta">
            {#if first.kind === "video"}<Pill label="Video" tone="hue-video" />{/if}
            <span>{when(first)}</span>
          </span>
        </span>
      </button>
      {#if rows.length}
        <ShortList {rows} allHref="/news" total={items.length - 1} onselect={(r) => open(r.link)} class="rest" />
      {/if}
    </div>
  {:else if commLinksStore.overview}
    <p class="dim">
      {commLinksStore.overview.online
        ? "Not read yet. The first check runs shortly after start."
        : "Online features are off, so Starlume doesn't read RSI's comm-links."}
    </p>
  {/if}
</Card>

<style>
  .news {
    container-type: inline-size;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .news :global(.rest) {
    border-top: 1px solid var(--border);
  }
  .lead {
    display: flex;
    align-items: center;
    gap: var(--gap);
    padding: var(--gap) var(--pad);
    text-align: left;
    cursor: pointer;
  }
  .lead:hover .lead-title {
    color: var(--primary-text);
  }
  .lead:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .media {
    flex: none;
    width: 40%;
    max-width: 150px;
    aspect-ratio: 5 / 3;
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--bg-sunk);
  }
  .media img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .lead-text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .lead-title {
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--type-caption);
    color: var(--text-dim);
  }
  p {
    margin: 0;
    padding: var(--gap) var(--pad);
  }
</style>
