<script lang="ts">
  // A try-out against the saved loadout: the saved one and the try-out as
  // outcome bars (the change beside the try-out's number), then Revert /
  // Save as new / Save on one quiet row. Without a saved loadout (`saved`
  // false) only the try-out and Save as new.
  import { Button } from "@veelume/ui";
  import type { EvalView } from "$lib/bindings";
  import OutcomeBar from "./OutcomeBar.svelte";

  let {
    was,
    now,
    changes,
    saved = true,
    saveLabel = "Save",
    name,
    onrevert,
    onsave,
    onsaveas,
  }: {
    was: EvalView | null | undefined;
    now: EvalView | null | undefined;
    changes: number;
    /** There is a saved loadout to compare with and write into. */
    saved?: boolean;
    saveLabel?: string;
    /** Suggested name for Save as new. */
    name: string;
    onrevert: () => void;
    onsave: () => void;
    onsaveas: (name: string) => Promise<string | null>;
  } = $props();

  let naming = $state(false);
  let newName = $state("");
  let error = $state("");

  const pct = (e: EvalView | null | undefined) =>
    e === undefined ? undefined : e?.difficulty ? Math.round(e.difficulty.controlled * 100) : null;
  const a = $derived(pct(was));
  const b = $derived(pct(now));
  const delta = $derived(a !== null && a !== undefined && b !== null && b !== undefined ? b - a : 0);
  const fig = (v: number | null | undefined) => (v === undefined ? "…" : v === null ? "—" : `${v}`);

  function startNaming() {
    newName = name;
    error = "";
    naming = true;
  }
  async function saveAs() {
    error = (await onsaveas(newName)) ?? "";
    if (!error) naming = false;
  }
</script>

{#snippet bar(e: EvalView | null | undefined)}<OutcomeBar d={e?.difficulty ?? null} height={8} />{/snippet}

<div class="try">
  <div class="cmp">
    {#if saved}
      <span class="k">saved</span>{@render bar(was)}<b>{fig(a)}</b>
    {/if}
    <span class="k">try-out</span>{@render bar(now)}<b
      >{fig(b)}{#if delta}<small class:up={delta > 0} class:dn={delta < 0}>{delta > 0 ? "+" : "−"}{Math.abs(delta)}</small>{/if}</b
    >
  </div>
  <div class="acts">
    {#if naming}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="input"
        bind:value={newName}
        aria-label="Name of the new loadout"
        autofocus
        onkeydown={(e) => e.key === "Enter" && void saveAs()}
      />
      <span class="grow"></span>
      <Button variant="secondary" onclick={() => (naming = false)}>Cancel</Button>
      <Button disabled={!newName.trim()} onclick={() => void saveAs()}>Save as new</Button>
    {:else}
      <span class="faint">{saved ? `${changes} change${changes === 1 ? "" : "s"}` : "Not saved yet"}</span>
      <span class="grow"></span>
      {#if saved}<Button variant="secondary" onclick={onrevert}>Revert</Button>{/if}
      <Button variant={!saved ? "primary" : "secondary"} onclick={startNaming}>Save as new</Button>
      {#if saved}<Button onclick={onsave}>{saveLabel}</Button>{/if}
    {/if}
  </div>
  {#if error}<p class="error">{error}</p>{/if}
</div>

<style>
  .try {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 0;
    border-block: 1px solid color-mix(in srgb, var(--text) 8%, transparent);
  }
  .cmp {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr) 64px;
    gap: 5px 10px;
    align-items: center;
  }
  .k {
    font: var(--font-caption);
    color: var(--text-dim);
  }
  b {
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
    text-align: right;
    white-space: nowrap;
  }
  small {
    font-size: 0.7rem;
    margin-left: 4px;
  }
  .up {
    color: var(--success-text);
  }
  .dn {
    color: var(--destructive-text);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-small);
  }
  .acts .input {
    width: 12rem;
    font-size: var(--text-small);
    padding-block: 3px;
  }
  .grow {
    flex: 1;
  }
  .faint {
    color: var(--text-faint);
  }
  .error {
    margin: 0;
  }
</style>
