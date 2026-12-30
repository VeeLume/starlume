<script module lang="ts">
  import Self from "./PulseCard.svelte";
  export { card };
</script>

<script lang="ts">
  // The dev tracker on Home: ops posts of the last two days first, then the
  // newest unread, three of each at most, then the newest posts, as many as
  // the card has room for, in the feed's shapes (monogram, lobby or kind
  // chip). Before the opt-in it is the explainer. Reads the store;
  // the poll runs Rust-side.
  import { Card, ShortList } from "@veelume/ui";
  import Pill from "$lib/components/Pill.svelte";
  import { onDestroy, onMount } from "svelte";
  import type { DevPostView } from "$lib/bindings";
  import { devtrackerStore, openPost, watchDevtracker } from "$lib/state/devtracker.svelte";
  import GateNotice from "./GateNotice.svelte";
  import Monogram from "$lib/components/Monogram.svelte";
  import { postAge } from "./time";

  const OPS_WINDOW_MS = 48 * 3600 * 1000;

  const overview = $derived(devtrackerStore.overview);
  const ops = $derived(
    (overview?.posts ?? [])
      .filter((p) => p.shown && p.ops && p.time_ms > Date.now() - OPS_WINDOW_MS)
      .slice(0, 3),
  );
  const unread = $derived(
    (overview?.posts ?? [])
      .filter((p) => p.unread && !ops.some((o) => o.key === p.key))
      .slice(0, 3),
  );

  /** As many as the card has room for are drawn. */
  const LINES = 12;
  const rows = $derived.by(() => {
    const picked = [...ops, ...unread];
    for (const p of overview?.posts ?? []) {
      if (picked.length >= LINES) break;
      if (p.shown && !picked.some((q) => q.key === p.key)) picked.push(p);
    }
    return picked.map((post) => ({ key: post.key, title: post.author, post }));
  });

  const headline = (p: DevPostView) => p.subject ?? p.body.replace(/\s+/g, " ");

  let stop: (() => void) | undefined;
  onMount(() => (stop = watchDevtracker()));
  onDestroy(() => stop?.());
</script>

{#snippet card()}<Self />{/snippet}

<Card flush>
  {#if overview?.gate.state === "closed"}
    <div class="gate"><GateNotice reason={overview.gate.reason} compact /></div>
  {:else if overview}
    <ShortList
      {rows}
      allHref="/devtracker"
      total={overview.posts.filter((p) => p.shown).length}
      empty={overview.fetched_at
        ? "No staff posts in the last 30 days made it through the filter."
        : "Waiting for the first check…"}
      onselect={(r) => void openPost(r.key)}
    >
      {#snippet row({ post: p })}
        <Monogram name={p.author} size={28} />
        <span class="txt">
          <span class="who">
            <b>{p.author}</b>
            {#if p.kind === "chat"}
              {#if p.place}<Pill label="# {p.place}" tone="hue-chat" />{/if}
            {:else}
              <Pill label={p.kind === "thread" ? "Thread" : "Reply"} tone={p.kind === "thread" ? "hue-thread" : "hue-reply"} />
            {/if}
            {#if p.ops}<Pill label="ops" tone="primary" />{/if}
          </span>
          <span class="line">
            <span class="what">{headline(p)}</span>
            <span class="when">{postAge(p.time_ms)}</span>
          </span>
        </span>
      {/snippet}
    </ShortList>
  {/if}
</Card>

<style>
  .gate {
    padding: var(--gap) var(--pad);
  }
  .txt {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .who,
  .line {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .line {
    align-items: baseline;
    gap: 12px;
  }
  b {
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .what {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-dim);
  }
  .when {
    font-size: var(--type-caption);
    color: var(--text-dim);
    white-space: nowrap;
  }
</style>
