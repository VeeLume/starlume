<script lang="ts" module>
  export interface Part {
    key: string;
    name: string;
    /** Under the name: a count with the bar's unit, or its own words. */
    sub: number | string;
    /** How full its bar is, 0 to 100. */
    fill: number;
    /** Where you are. */
    me?: boolean;
    tip?: string;
  }
</script>

<script lang="ts">
  // The parts of what the list is of, side by side in the list's head: a
  // faction's ranks, a kind's sizes. Each has a bar of how much of it is yours.
  // A press shows only that part, another one all of them again.
  let {
    label,
    parts,
    picked,
    unit = undefined,
    hue = "var(--success)",
    onpick,
  }: {
    label: string;
    parts: Part[];
    /** A part's key, "" for all. */
    picked: string;
    /** What a count counts, for one and for more; dropped where it is tight. */
    unit?: [string, string];
    /** The bars' colour, when they say something else than what is yours. */
    hue?: string;
    onpick: (key: string) => void;
  } = $props();

  const fmt = (n: number) => n.toLocaleString("en-US");
</script>

<div class="ladder" style:--fill={hue} role="group" aria-label={label}>
  {#each parts as p (p.key)}
    <button type="button" class:me={p.me} class:on={p.key === picked} aria-pressed={p.key === picked} data-tip={p.tip} onclick={() => onpick(p.key === picked ? "" : p.key)}>
      <i><u style:width="{p.fill}%"></u></i>
      <span>{p.name}</span>
      <small>{typeof p.sub === "number" ? fmt(p.sub) : p.sub}{#if unit}{" "}<em>{unit[p.sub === 1 ? 0 : 1]}</em>{/if}</small>
    </button>
  {/each}
</div>

<style>
  .ladder {
    container-type: inline-size;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    margin: 4px 6px -6px;
  }
  button {
    all: unset;
    display: block;
    min-width: 0;
    padding: 6px 4px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  i {
    display: block;
    height: 8px;
    margin-bottom: 6px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--muted);
  }
  u {
    display: block;
    height: 100%;
    background: var(--fill);
  }
  button:hover {
    background: var(--secondary);
  }
  .on,
  .on:hover {
    background: color-mix(in oklab, var(--fill) 22%, var(--background));
  }
  .on i {
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }
  .on > span {
    color: var(--text-strong);
  }
  button > span,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.75rem;
    line-height: 1.3;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--text-faint);
  }
  em {
    font-style: normal;
  }
  @container (max-width: 520px) {
    em {
      display: none;
    }
  }
  button:hover > span {
    color: var(--text);
  }
  .me > span {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
</style>
