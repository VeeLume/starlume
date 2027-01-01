<script lang="ts">
  // A ship's ratings large: what each one is, its points in the ship's class,
  // the figure behind it, and a thin bar for where it stands among all ships.
  import type { Rating, ShipClass } from "./model/fleet";

  let {
    ratings,
    cls,
    count,
    was = undefined,
    small = false,
  }: {
    ratings: Rating[];
    cls: ShipClass;
    /** How many ships the bars compare. */
    count: number;
    /** The same ship before: what moved says what it was. */
    was?: Rating[];
    small?: boolean;
  } = $props();

  // "265 per shot" as its figure and the words around it, which go where the
  // tile is too narrow for both.
  const cut = (raw: string) => /^([^\d+]*)(\+?\d[\d.,]*[kM]?)(.*)$/.exec(raw)?.slice(1) ?? ["", raw, ""];
</script>

<div class="rated" class:small>
  <p>
    <b>{cls.name}</b><span data-tip="Rated against {cls.count} {cls.name.toLowerCase()}. 5 is typical.">{cls.note}</span>
    <em><i></i>all ships</em>
  </p>
  <div class="tiles">
    {#each ratings as r, i (r.id)}
      {@const old = was?.[i]}
      {@const [before, figure, after] = cut(r.raw)}
      {@const moved = old && r.value !== old.value && r.raw !== old.raw}
      <div class="tile" style:--hue={r.hue} style:--on="{r.strength * 100}%" data-tip={r.tip}>
        <span>{r.label}</span>
        <b>{r.text}</b>
        <small class:up={moved && (r.value ?? 0) > (old.value ?? 0)} class:down={moved && (r.value ?? 0) < (old.value ?? 0)}><span>{before}</span>{figure}<span>{after}</span></small>
        <i><u style:width="{(r.among ?? 0) * 100}%"></u></i>
      </div>
    {/each}
  </div>
</div>

<style>
  .rated {
    container-type: inline-size;
  }
  p {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 8px;
    margin: 0 0 7px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  p b {
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  em {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin-left: auto;
    font-style: normal;
  }
  em i {
    width: 16px;
    height: 3px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 80%, transparent);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }
  .tile {
    min-width: 0;
    padding: 8px 10px 9px;
    border-radius: 9px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
  }
  .tile > span {
    display: block;
    font-size: 0.8125rem;
    font-weight: 500;
  }
  .tile > b {
    display: block;
    font-size: 1.375rem;
    line-height: 1.15;
    font-weight: 700;
    color: var(--foreground);
  }
  .tile > small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.75rem;
    color: color-mix(in oklab, var(--foreground) 78%, transparent);
  }
  .tile > small.up {
    color: var(--success-text);
  }
  .tile > small.down {
    color: var(--destructive-text);
  }
  .tile > i {
    display: block;
    height: 3px;
    margin-top: 6px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 16%, transparent);
  }
  u {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 80%, transparent);
  }
  .small .tile {
    padding: 5px 9px 7px;
  }
  .small .tile > b {
    font-size: 1.0625rem;
  }
  .small .tile > span {
    font-size: 0.75rem;
  }
  @container (max-width: 400px) {
    small span {
      display: none;
    }
  }
  @container (min-width: 560px) {
    .tiles {
      grid-template-columns: repeat(7, minmax(0, 1fr));
    }
  }
  /* Alpha's "per shot" is the one unit too long for seven in so little room. */
  @container (min-width: 560px) and (max-width: 720px) {
    .tile:first-child small span {
      display: none;
    }
  }
</style>
