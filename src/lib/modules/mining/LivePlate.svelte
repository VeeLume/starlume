<script lang="ts">
  // The laser over the game, under its LASER readout: what to set it to now,
  // the charge, the steps as a thin bar and what comes next. Sizes as in
  // $lib/overlay/glass.css.
  import { type LivePlateData, nextChange, settingWord } from "./plates";

  let { data }: { data: LivePlateData } = $props();

  const pct = (v: number) => Math.round(v * 100);
  const next = $derived(data.charge === null ? null : nextChange(data.rows, data.over, data.charge));
  const tone = $derived({ up: "", good: "ov-green", warn: "ov-red" }[data.todo.hue]);
</script>

<div class="plate">
  <div class="top">
    <span class="ov-lead small {tone}">
      {#if data.todo.dir !== "hold"}<svg class:turned={data.todo.dir === "down"} viewBox="0 0 18 14" aria-hidden="true"><path d="M9 0 18 14H0z" /></svg>{/if}
      {settingWord(data.todo.value)}{#if data.todo.word}<small class={tone}>{data.todo.word}</small>{/if}
    </span>
    {#if data.show.charge}
      <span class="ov-f"><b>{data.charge === null ? "–" : pct(data.charge)}</b><small>charge</small></span>
    {/if}
  </div>
  {#if data.show.bar && !data.lost}
    <div class="bar">
      {#each data.rows as r (r.from)}
        <i class="ov-{r.tone}" style:left="{r.from * 100}%" style:width="calc({(r.to - r.from) * 100}% - 1px)"></i>
      {/each}
      {#if data.over < 1}<i class="ov-bad" style:left="{data.over * 100}%" style:width="{(1 - data.over) * 100}%"></i>{/if}
      {#if data.charge !== null}<em style:left="{data.charge * 100}%"></em>{/if}
    </div>
  {/if}
  {#if data.lost}
    <p>charge not read</p>
  {:else if data.show.next && next}
    <p>
      {#if "overcharge" in next}
        overcharge at <b>{pct(next.overcharge)}</b>
      {:else}
        then <b>{settingWord(next.value)}</b> at <b>{pct(next.at)}</b>
      {/if}
    </p>
  {/if}
</div>

<style>
  .plate {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 9px);
    padding: calc(var(--s) * 13px) calc(var(--s) * 14px);
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .top svg {
    flex: none;
    width: calc(var(--s) * 19px);
    height: calc(var(--s) * 16px);
    fill: currentColor;
  }
  .turned {
    transform: rotate(180deg);
  }
  .ov-lead small {
    font-family: var(--font-body);
    font-weight: 600;
  }
  .ov-lead small.ov-green {
    color: var(--success-text);
  }
  .ov-f {
    align-items: flex-end;
    gap: 0;
  }
  .ov-f b {
    font-size: calc(var(--s) * 22px);
  }
  .bar {
    position: relative;
    height: calc(var(--s) * 5px);
    margin-block: calc(var(--s) * 2px);
  }
  .bar i {
    position: absolute;
    top: 0;
    height: 100%;
    background: var(--c);
    box-shadow: 0 0 calc(var(--s) * 7px) var(--c);
  }
  .bar em {
    position: absolute;
    top: calc(var(--s) * -6px);
    width: calc(var(--s) * 3px);
    height: calc(var(--s) * 17px);
    margin-left: calc(var(--s) * -1px);
    border-radius: calc(var(--s) * 2px);
    background: var(--foreground);
    box-shadow: 0 0 calc(var(--s) * 4px) var(--sunk);
  }
  p {
    margin: 0;
    font-size: calc(var(--s) * 17px);
    color: color-mix(in srgb, var(--foreground) 82%, transparent);
  }
  p b {
    font: 700 calc(var(--s) * 18px) / 1 var(--font-display);
    color: var(--foreground);
  }
</style>
