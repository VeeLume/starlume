<script lang="ts">
  // The hover card of a part or a crew (hovercard.svelte.ts): each effect with
  // a bar to the left or right of nothing, green where it helps and red where
  // it hurts, or the lasers it brings with their modules.
  import { FX_COLUMNS, helps, signed } from "./format";
  import { TIP_BESIDE, TIP_ID, type PartTipState } from "./hovercard.svelte";

  let { tip }: { tip: PartTipState } = $props();

  const GAP = 10;
  const EDGE = 8;

  const part = $derived(tip.shown?.part);
  const effects = $derived.by(() => {
    const fx = part?.fx;
    if (!fx) return [];
    return FX_COLUMNS.filter((c) => fx[c.key] !== 0)
      .map((c) => ({ key: c.key, word: c.word[0].toUpperCase() + c.word.slice(1), v: fx[c.key], good: helps(c.key, fx[c.key]) }))
      .sort((a, b) => Math.abs(b.v) - Math.abs(a.v));
  });

  let card = $state<HTMLElement | null>(null);
  // Beside the row, so the list stays readable: on its left, else its right.
  $effect(() => {
    const on = tip.shown?.on;
    if (!on || !card) return;
    card.showPopover();
    const row = (on.closest(`[${TIP_BESIDE}]`) ?? on).getBoundingClientRect();
    const { width, height } = card.getBoundingClientRect();
    const before = row.left - GAP - width;
    const after = Math.min(row.right + GAP, innerWidth - EDGE - width);
    card.style.left = `${before >= EDGE ? before : after}px`;
    card.style.top = `${Math.max(EDGE, Math.min(on.getBoundingClientRect().top, innerHeight - EDGE - height))}px`;
  });
</script>

<svelte:window onscrollcapture={tip.hide} onkeydowncapture={tip.hide} onblur={tip.hide} />

{#if part}
  <div bind:this={card} id={TIP_ID} role="tooltip" popover="manual" class="shadow-lg">
    <p><b>{part.title}</b>{#if part.detail}<small>{part.detail}</small>{/if}</p>
    {#if part.facts?.length}
      <dl>
        {#each part.facts as f (f.label)}
          <dt>{f.label}</dt>
          <dd class="fact">{f.value}</dd>
        {/each}
      </dl>
    {/if}
    {#if effects.length}
      <dl>
        {#each effects as e (e.key)}
          <dt>{e.word}</dt>
          <dd class:good={e.good}>
            <span class="bar"><i class:less={e.v < 0} style:width="{Math.min(Math.abs(e.v), 100) / 2}%"></i></span>
            <span class="fig">{signed(e.v)}%</span>
          </dd>
        {/each}
      </dl>
    {/if}
    {#each part.lasers ?? [] as l, i (i)}
      <div class="laser">
        <span>{l.name}</span>
        <span class="mods">
          {#each l.modules as m, k (k)}<span class="mod" style:--hue={m.hue}>{m.name}</span>{/each}
        </span>
      </div>
    {/each}
    {#if part.note}<p class="note">{part.note}</p>{/if}
  </div>
{/if}

<style>
  div[popover] {
    position: fixed;
    inset: auto;
    margin: 0;
    width: 272px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--popover);
    color: var(--text);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  p {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 10px;
    margin: 0;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  b {
    font-weight: var(--weight-semibold);
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px 14px;
    align-items: center;
    margin: 10px 0 0;
  }
  dt {
    color: var(--text-dim);
  }
  dd {
    --tone: var(--destructive);
    display: grid;
    grid-template-columns: minmax(0, 1fr) 48px;
    gap: 10px;
    align-items: center;
    margin: 0;
  }
  dd.fact {
    display: block;
    text-align: right;
    font-weight: var(--weight-semibold);
  }
  .note {
    margin-top: 10px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  dd.good {
    --tone: var(--success);
  }
  .bar {
    position: relative;
    height: 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  /* Nothing, which the bars start from. */
  .bar::after {
    content: "";
    position: absolute;
    inset: -3px auto -3px calc(50% - 0.5px);
    width: 1px;
    background: var(--text-faint);
  }
  i {
    position: absolute;
    inset: 0 auto 0 50%;
    border-radius: 0 3px 3px 0;
    background: color-mix(in srgb, var(--tone) 80%, transparent);
  }
  i.less {
    inset: 0 50% 0 auto;
    border-radius: 3px 0 0 3px;
  }
  .fig {
    text-align: right;
    font-weight: var(--weight-semibold);
    color: var(--destructive-text);
  }
  .good .fig {
    color: var(--success-text);
  }
  .laser {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-top: 10px;
    color: var(--text-dim);
  }
  .mods {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 4px;
  }
  .mod {
    padding: 1px 7px;
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 14%, transparent);
  }
</style>
