<script lang="ts">
  // The rock over the game: what it is, whether it cracks and how long that
  // takes, and what the laser does at which charge. Before a scan, what the
  // overlay waits for. Sizes as in $lib/overlay/glass.css.
  import OreCube from "$lib/components/OreCube.svelte";
  import type { RockShown } from "./plates";

  let { wait, rock, charge = null }: { wait: string; rock: RockShown | null; charge?: number | null } = $props();
</script>

{#if rock}
  <!-- Keyed on the rock: a result that changes (a corrected read, the next
       rock) redraws the head with a short tint, so it never swaps figures
       unseen (playtest 2026-12-09). The tint is a background: no shift. -->
  {#key `${rock.name} ${rock.mass}`}
    <header class="changed">
      <i><OreCube hue={rock.hue} /></i>
      <b class="ov-glow">{rock.name}</b>
      {#if rock.verdict}<span class="verdict ov-glow" style:color={rock.verdict.hue}>{rock.verdict.word}</span>{/if}
      <small><span>{rock.mass}</span><span>{rock.time}</span></small>
    </header>
  {/key}
  {#if rock.no}
    <div class="no"><b class="ov-glow ov-red">{rock.no.word}</b>{#if rock.no.say}<span>{rock.no.say}</span>{/if}</div>
  {/if}
  {#if rock.back}<p>{rock.back}</p>{/if}
  {#if rock.ladder}
    <div class="ladder">
      {#each rock.ladder.steps as t (t.from)}
        <i class="ov-{t.tone}" style:bottom="{t.from * 100}%" style:height="calc({(t.to - t.from) * 100}% - 2px)"></i>
      {/each}
      {#each rock.ladder.labels as l (l.at)}
        <span class="say" class:good={l.good} class:ov-glow={l.good} style:bottom="{l.at * 100}%">{l.text}</span>
      {/each}
      {#each rock.ladder.marks as m (m)}
        <span class="mark" style:bottom="{m * 100}%">{Math.round(m * 100)}</span>
      {/each}
      {#if charge !== null}<em style:bottom="{charge * 100}%"></em>{/if}
    </div>
  {/if}
  {#if rock.why}<p class="why">{rock.why}</p>{/if}
{:else}
  <p>{wait}</p>
{/if}

<style>
  header {
    display: grid;
    grid-template-columns: calc(var(--s) * 28px) minmax(0, 1fr) auto;
    align-items: center;
    column-gap: calc(var(--s) * 10px);
    margin: calc(var(--s) * 16px) calc(var(--s) * 18px) calc(var(--s) * 14px);
  }
  header b {
    overflow: hidden;
    text-overflow: ellipsis;
    font: 700 calc(var(--s) * 34px) / 1.1 var(--font-display);
  }
  /* The glow is not cut with a long name. */
  header b {
    padding-block: calc(var(--s) * 8px);
    margin-block: calc(var(--s) * -8px);
  }
  .verdict {
    font-size: calc(var(--s) * 22px);
    font-weight: 600;
  }
  header small {
    grid-column: 2 / -1;
    display: flex;
    justify-content: space-between;
    min-height: 1.25em;
  }
  .changed {
    border-radius: calc(var(--s) * 5px);
    animation: changed 1.6s ease-out;
  }
  @keyframes changed {
    from {
      background: color-mix(in srgb, var(--primary) 34%, transparent);
      box-shadow: 0 0 0 calc(var(--s) * 5px) color-mix(in srgb, var(--primary) 34%, transparent);
    }
    to {
      background: transparent;
      box-shadow: 0 0 0 calc(var(--s) * 5px) transparent;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .changed {
      animation: none;
    }
  }
  p,
  .no {
    margin: calc(var(--s) * 14px) calc(var(--s) * 18px);
    font-size: calc(var(--s) * 20px);
    white-space: normal;
  }
  .no b {
    display: block;
    font: 700 calc(var(--s) * 34px) / 1.1 var(--font-display);
  }
  .no span {
    display: block;
    margin-top: calc(var(--s) * 6px);
  }
  .why {
    font-size: calc(var(--s) * 16px);
  }
  .ladder {
    position: relative;
    height: calc(var(--s) * 200px);
    margin: calc(var(--s) * 4px) calc(var(--s) * 18px) calc(var(--s) * 18px);
  }
  .ladder i {
    position: absolute;
    left: 0;
    width: calc(var(--s) * 7px);
    border-radius: calc(var(--s) * 4px);
    background: var(--c);
    box-shadow: 0 0 calc(var(--s) * 8px) var(--c);
  }
  .say,
  .mark {
    position: absolute;
    transform: translateY(50%);
  }
  .say {
    left: calc(var(--s) * 26px);
    font-size: calc(var(--s) * 20px);
    color: color-mix(in srgb, var(--foreground) 88%, transparent);
  }
  .say.good {
    font-size: calc(var(--s) * 24px);
    font-weight: 600;
    color: var(--success-text);
  }
  .mark {
    right: 0;
    font: 700 calc(var(--s) * 18px) / 1 var(--font-display);
    color: color-mix(in srgb, var(--foreground) 82%, transparent);
  }
  em {
    position: absolute;
    left: calc(var(--s) * -7px);
    width: calc(var(--s) * 22px);
    height: calc(var(--s) * 3px);
    border-radius: calc(var(--s) * 2px);
    background: var(--foreground);
    box-shadow: 0 0 0 calc(var(--s) * 2px) color-mix(in srgb, var(--sunk) 70%, transparent);
    transform: translateY(50%);
  }
</style>
