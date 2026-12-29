<script lang="ts">
  // The mining layer's rock plate (decision 01a21715): what the layer waits
  // for, then the rock and the facts the player picked (plates.ts). Sized
  // in px of a 2560x1440 screen times --s, which the host sets.
  import type { RockFacts, Status } from "./plates";

  let { status, rock, charge = null }: { status: Status; rock: RockFacts | null; charge?: number | null } = $props();

  const pct = (v: number) => Math.round(v * 100);
  const nowRow = $derived(charge === null || !rock?.rows ? -1 : rock.rows.findIndex((r) => charge < r.to));
</script>

<div class="status">
  <span class="dot {status.tone}" aria-hidden="true"></span>{status.text}{#if status.aside}<em>{status.aside}</em>{/if}
</div>
{#if rock}
  <!-- Keyed on the rock: a result that changes (a corrected read, the next
       rock) redraws the line with a short tint, so it never swaps numbers
       unseen (playtest 2026-12-09). The tint is a background: no shift. -->
  {#key `${rock.name} ${rock.mass}`}
    <div class="name changed">
      <b>{rock.name}</b>
      {#if rock.mass}<span>{rock.mass}</span>{/if}
      {#if rock.verdict}<span class="chip" style:--hue={rock.verdict.hue}>{rock.verdict.word}</span>{/if}
    </div>
  {/key}
  {#if rock.tiles.length}
    <div class="tiles">
      {#each rock.tiles as t (t.label)}
        <div class="tile"><b>{t.value}</b><span>{t.label}</span></div>
      {/each}
    </div>
  {/if}
  {#if rock.tries}
    {@const t = rock.tries}
    <div class="tries">
      <div class="tbar">
        <i class="t-good" style:flex={t.crack}></i>
        <i class="t-warn2" style:flex={t.over}></i>
        <i class="t-climb" style:flex={t.slow}></i>
      </div>
      <div class="tl">
        <span>{t.runs} tries</span><span>{t.crack} crack</span>
        {#if t.over}<span>{t.over} overcharge</span>{/if}
        {#if t.slow}<span>{t.slow} too slow</span>{/if}
      </div>
    </div>
  {/if}
  {#if rock.composition}
    <div class="comp">
      {#each rock.composition as c, i (i)}
        <div class="cr" class:inert={c.inert}>
          <span>{c.name}</span><span class="track"><i style:width="{c.pct}%"></i></span><small>{c.pct.toFixed(1)}%</small>
        </div>
      {/each}
    </div>
  {/if}
  {#if rock.rows?.length}
    <div class="steps">
      <div class="step head"><span></span><span>charge</span><span>laser</span></div>
      {#each rock.rows as r, i (r.from)}
        <div class="step t-{r.tone}" class:now={i === nowRow}>
          <i></i><small>{pct(r.from)} – {pct(r.to)}</small><span>{r.value}{#if r.word}&nbsp;{r.word}{/if}</span>
        </div>
      {/each}
    </div>
  {/if}
  {#if rock.why}<p class="why">{rock.why}</p>{/if}
{/if}

<style>
  .status {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 14px);
    color: var(--text-dim);
  }
  .status em {
    font-style: normal;
    margin-left: auto;
  }
  .dot {
    width: calc(var(--s) * 8px);
    height: calc(var(--s) * 8px);
    border-radius: 50%;
    flex: none;
  }
  .dot.good {
    background: var(--success);
    box-shadow: 0 0 calc(var(--s) * 6px) var(--success);
  }
  .dot.wait {
    background: var(--text-dim);
  }
  .dot.warn {
    background: var(--warning);
    box-shadow: 0 0 calc(var(--s) * 6px) var(--warning);
  }
  .name {
    display: flex;
    align-items: baseline;
    gap: calc(var(--s) * 10px);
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
  .name b {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 24px);
    color: var(--text-strong);
  }
  .name span {
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 16px);
    color: var(--text-dim);
  }
  .name .chip {
    margin-left: auto;
    font-size: calc(var(--s) * 14px);
    font-weight: 500;
    padding: calc(var(--s) * 3px) calc(var(--s) * 10px);
    border-radius: 999px;
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 16%, transparent);
    white-space: nowrap;
  }
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: calc(var(--s) * 8px);
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 2px);
    padding: calc(var(--s) * 6px) calc(var(--s) * 10px);
    border-radius: calc(var(--s) * 7px);
    background: color-mix(in srgb, var(--bg-sunk) 80%, transparent);
  }
  .tile b {
    font-family: var(--font-mono);
    font-weight: 500;
    font-size: calc(var(--s) * 19px);
    color: var(--text-strong);
  }
  .tile span {
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .tries {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 4px);
  }
  .tbar {
    display: flex;
    gap: 1px;
    height: calc(var(--s) * 8px);
    border-radius: calc(var(--s) * 3px);
    overflow: hidden;
  }
  .tl {
    display: flex;
    gap: calc(var(--s) * 12px);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 12px);
    color: var(--text-dim);
  }
  .comp {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 4px);
  }
  .cr {
    display: grid;
    grid-template-columns: calc(var(--s) * 70px) 1fr calc(var(--s) * 44px);
    gap: calc(var(--s) * 8px);
    align-items: center;
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 13px);
    color: var(--text);
  }
  .cr .track {
    position: relative;
    height: calc(var(--s) * 7px);
    border-radius: calc(var(--s) * 3px);
    overflow: hidden;
    background: color-mix(in srgb, var(--text) 12%, transparent);
  }
  .cr .track i {
    position: absolute;
    inset: 0 auto 0 0;
    background: color-mix(in srgb, var(--hue-teal) 70%, transparent);
  }
  .cr.inert {
    color: var(--text-dim);
  }
  .cr.inert .track i {
    background: color-mix(in srgb, var(--text) 28%, transparent);
  }
  .cr small {
    font-size: calc(var(--s) * 12px);
    color: var(--text-dim);
    text-align: right;
  }
  .steps {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 4px);
  }
  .step {
    display: grid;
    grid-template-columns: calc(var(--s) * 12px) calc(var(--s) * 84px) 1fr;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 15px);
    border-radius: calc(var(--s) * 4px);
  }
  .step.head {
    font-size: calc(var(--s) * 12px);
    color: var(--text-dim);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .step i {
    width: calc(var(--s) * 12px);
    height: calc(var(--s) * 12px);
    border-radius: calc(var(--s) * 3px);
  }
  .step small {
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .step.now {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .step.t-good span {
    color: var(--success-text);
  }
  .why {
    margin: 0;
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  /* the steps' tones, as the Calculator's charge bar draws them */
  .t-climb {
    --tone: color-mix(in srgb, var(--text) 22%, transparent);
  }
  .t-good {
    --tone: color-mix(in srgb, var(--success) 75%, transparent);
  }
  .t-warn1 {
    --tone: color-mix(in srgb, var(--destructive) 40%, transparent);
  }
  .t-warn2 {
    --tone: color-mix(in srgb, var(--destructive) 70%, transparent);
  }
  .step i,
  .tbar i {
    background: var(--tone);
  }
</style>
