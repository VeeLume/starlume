<script lang="ts">
  // What became of a scan that was not taken over: no panel in the picture, or
  // values that did not check out. A wrong value is worse than none, so the
  // calculator keeps the rock from before; what was read goes to the editor on
  // a press.
  import { Button } from "@veelume/ui";
  import { X } from "lucide-svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { captureScan, dismissCapture, miningStore, readingAccepted, useCapture } from "$lib/state/mining.svelte";

  let { onedit }: { onedit: () => void } = $props();

  const capture = $derived(miningStore.capture?.kind === "rock" ? miningStore.capture : null);
  const reading = $derived(capture?.rock ?? null);
  const busy = $derived(miningStore.capturing !== null);
  const unsure = $derived(!!reading?.found && !readingAccepted(capture));
  const text = $derived(
    miningStore.captureError
      ? miningStore.captureError
      : reading && !reading.found
        ? "No SCAN RESULTS panel in that picture. It shows in mining mode, with a rock scanned."
        : unsure
          ? `${reading?.unsure.length ? `${reading.unsure.join(", ")} did not check out` : "Not every value could be read"}. The rock from before stays.`
          : "",
  );

  function again() {
    const c = dataStore.channel;
    if (c) void captureScan(c, "rock");
  }
  function type() {
    if (capture) useCapture(capture);
    dismissCapture();
    onedit();
  }
</script>

{#if text}
  <div class="note" role="status">
    {#if unsure && capture?.preview}<img src={capture.preview} alt="The scan panel as it was read" />{/if}
    <div>
      <p>{text}</p>
      {#if unsure}
        {#each reading?.notes ?? [] as n (n)}<small>{n}</small>{/each}
        <span class="acts">
          <Button variant="secondary" disabled={busy} onclick={again}>Read again</Button>
          <Button variant="secondary" onclick={type}>Type it in with what was read</Button>
        </span>
      {/if}
    </div>
    <button type="button" onclick={dismissCapture} aria-label="Dismiss"><X size={15} /></button>
  </div>
{/if}

<style>
  .note {
    display: flex;
    flex: none;
    gap: 14px;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--warning-tint);
    font-size: 0.875rem;
  }
  .note > div {
    flex: 1;
    min-width: 0;
  }
  p {
    margin: 0;
    color: var(--warning-text);
  }
  small {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  img {
    max-width: 40%;
    max-height: 180px;
    border-radius: 4px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  button {
    all: unset;
    display: inline-flex;
    align-self: start;
    padding: 2px;
    border-radius: 4px;
    color: var(--text-dim);
    cursor: pointer;
  }
  button:hover {
    color: var(--text);
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
  }
</style>
