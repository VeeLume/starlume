<script lang="ts" module>
  export interface BigFigure {
    /** "" while it is measured. */
    value: string;
    tone?: "good" | "warn" | "bad" | "";
    /** Points it changed by, and whether that is for the better. */
    diff?: number;
    better?: boolean;
    label: string;
  }
</script>

<script lang="ts">
  // The top of Loadouts and Crew: what is measured, and its two figures, the
  // first one the answer.
  import type { Snippet } from "svelte";
  import { signed } from "./format";

  let { main, second, children }: { main: BigFigure; second: BigFigure; children: Snippet } = $props();
</script>

{#snippet big(f: BigFigure)}
  <span><b class={f.tone ?? ""}>{f.value}</b>{#if f.diff}<em class:good={f.better} class:bad={!f.better}>{signed(f.diff)}</em>{/if}</span>
  <small>{f.label}</small>
{/snippet}

<header>
  <div class="what">{@render children()}</div>
  <div class="big">{@render big(main)}</div>
  <div class="big two">{@render big(second)}</div>
</header>

<style>
  header {
    display: flex;
    align-items: flex-end;
    gap: 36px;
    flex: none;
    padding: 8px 0 22px;
  }
  .what {
    flex: 1;
    min-width: 0;
  }
  .big {
    flex: none;
    white-space: nowrap;
  }
  span {
    display: flex;
    align-items: baseline;
    min-height: 46px;
  }
  b {
    font-size: 2.875rem;
    font-weight: var(--weight-semibold);
    line-height: 46px;
    letter-spacing: -0.02em;
  }
  em {
    margin-left: 8px;
    font-style: normal;
    font-weight: var(--weight-semibold);
  }
  .two span {
    align-items: flex-end;
  }
  .two b {
    font-size: 1.625rem;
    line-height: 34px;
    letter-spacing: 0;
  }
  .two em {
    line-height: 30px;
  }
  small {
    display: block;
    margin-top: 6px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .warn {
    color: var(--warning-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  @media (max-width: 1500px) {
    header {
      gap: 24px;
    }
  }
  @media (max-width: 900px) {
    header {
      flex-wrap: wrap;
    }
    .what {
      flex-basis: 100%;
    }
  }
</style>
