<script lang="ts">
  // The left column of a page that browses a catalog: what the list can be of,
  // and in its foot how old the reading of what is yours is, with the way to
  // read it again. In the head's menu in a narrower window.
  import type { Snippet } from "svelte";
  import { Button } from "@veelume/ui";

  let {
    label,
    top = undefined,
    children,
    note,
    read,
    busy,
    onread = undefined,
    error = "",
  }: {
    label: string;
    /** Stays while the rest scrolls. */
    top?: Snippet;
    children: Snippet;
    /** "Ranks read 3 d ago". */
    note: string;
    /** It was read before. */
    read: boolean;
    busy: boolean;
    /** Without it, reading is off and the foot leads to its setting; null when
     *  it is read by itself. */
    onread?: (() => void) | null;
    error?: string;
  } = $props();
</script>

<nav class="rail" aria-label={label}>
  {@render top?.()}
  <div class="scroll">{@render children()}</div>
  <div class="foot">
    <span>{note}</span>
    {#if onread}
      <Button variant={read ? "secondary" : "primary"} onclick={onread} disabled={busy}>{busy ? "Reading…" : read ? "Read again" : "Read them"}</Button>
    {:else if onread === undefined}
      <Button variant="secondary" href="/settings/online">Turn on</Button>
    {/if}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 32px;
    padding: 8px 0 10px 10px;
    border-top: 1px solid var(--border);
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .error {
    margin: 0;
    padding: 0 0 10px 10px;
    font-size: 0.75rem;
  }
</style>
