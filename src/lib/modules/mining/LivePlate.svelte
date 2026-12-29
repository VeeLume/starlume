<script lang="ts">
  // The mining layer's live plate (decision 01a21715): what to do now, and
  // the parts the player picked (plates.ts): the charge, the steps as a thin
  // bar with the charge on it, what changes next. Sized in px of a
  // 2560x1440 screen times --s, which the host sets.
  import { type LivePlateData, nextChange } from "./plates";

  let { data }: { data: LivePlateData } = $props();

  const pct = (v: number) => Math.round(v * 100);
  const next = $derived(data.charge === null ? null : nextChange(data.rows, data.over, data.charge));
</script>

<div class="now">
  <span class="do h-{data.todo.hue}">
    {#if data.todo.dir === "up"}<svg viewBox="0 0 18 14" aria-hidden="true"><path d="M9 0 18 14H0z" /></svg>{/if}
    {data.todo.value}
    {#if data.todo.dir === "down"}<svg viewBox="0 0 18 14" aria-hidden="true"><path d="M9 14 0 0h18z" /></svg>{/if}
    {#if data.todo.word}<small>{data.todo.word}</small>{/if}
  </span>
  {#if data.show.charge}
    <span class="charge"><b>{data.charge === null ? "–" : pct(data.charge)}</b><span>charge</span></span>
  {/if}
</div>
{#if data.show.bar && !data.lost}
  <div class="bar">
    {#each data.rows as r (r.from)}
      <i class="t-{r.tone}" style:left="{r.from * 100}%" style:width="{(r.to - r.from) * 100}%"></i>
    {/each}
    {#if data.over < 1}<i class="t-bad" style:left="{data.over * 100}%" style:width="{(1 - data.over) * 100}%"></i>{/if}
    {#if data.charge !== null}<span class="ptr" style:left="{data.charge * 100}%"></span>{/if}
  </div>
{/if}
{#if data.lost}
  <div class="next">charge not read</div>
{:else if data.show.next && next}
  <div class="next">
    {#if "overcharge" in next}
      overcharge at charge <b>{pct(next.overcharge)}</b>
    {:else}
      next <b>{next.value}</b> at charge <b>{pct(next.at)}</b>
    {/if}
  </div>
{/if}

<style>
  .now {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 10px);
  }
  .do {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 34px);
    line-height: 1;
    color: var(--h);
  }
  .do small {
    font-size: calc(var(--s) * 16px);
  }
  .do svg {
    width: calc(var(--s) * 18px);
    height: calc(var(--s) * 14px);
    fill: currentColor;
  }
  .h-up {
    --h: color-mix(in srgb, var(--text-strong) 90%, var(--warning) 10%);
  }
  .h-good {
    --h: var(--success);
  }
  .h-warn {
    --h: color-mix(in srgb, var(--destructive) 60%, var(--hue-apricot));
  }
  .charge {
    margin-left: auto;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-family: var(--font-mono);
    line-height: 1.1;
  }
  .charge b {
    font-size: calc(var(--s) * 18px);
    font-weight: 500;
    color: var(--text-strong);
  }
  .charge span {
    font-size: calc(var(--s) * 11px);
    color: var(--text-dim);
  }
  .bar {
    position: relative;
    height: calc(var(--s) * 8px);
    margin-top: calc(var(--s) * 3px);
  }
  .bar i {
    position: absolute;
    top: 0;
    height: 100%;
    background: var(--tone);
    box-shadow: inset calc(var(--s) * -1px) 0 0 color-mix(in srgb, var(--bg) 84%, transparent);
  }
  .bar .ptr {
    position: absolute;
    top: calc(var(--s) * -3px);
    width: calc(var(--s) * 2px);
    height: calc(var(--s) * 14px);
    background: var(--text-strong);
    box-shadow: 0 0 calc(var(--s) * 4px) var(--text-strong);
  }
  .next {
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .next b {
    font-weight: 500;
    color: var(--text);
  }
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
  .t-bad {
    --tone: color-mix(in srgb, var(--destructive) 90%, transparent);
  }
</style>
