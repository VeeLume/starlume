<script lang="ts" module>
  /** What the list is laid out in, its head and every row: name, share, masses,
   *  the most common mass, the ship's split, what it cracks. */
  export const LINE = "rock-line";
</script>

<script lang="ts">
  // One rock in the finder's list: what it is and where, the share it is
  // about, its masses on the scale every row shares, and how the ship does.
  import type { AreaRockView, ClassSharesView } from "$lib/bindings";
  import ClassBar from "./ClassBar.svelte";
  import { kt, massAt, oreName, pct } from "./format";

  let {
    rock,
    where = "",
    share,
    classes,
    ship,
    on,
    onclick,
  }: {
    rock: AreaRockView;
    where?: string;
    share: number;
    classes: ClassSharesView | null;
    /** There is a ship to say something about. */
    ship: boolean;
    on: boolean;
    onclick: () => void;
  } = $props();

  // "L2-C" never breaks at its hyphen (a word joiner on both sides).
  const place = $derived(where.replaceAll("-", "\u2060-\u2060"));
  const good = $derived(classes ? classes.easy + classes.manageable : null);
</script>

<button
  type="button"
  class="row {LINE}"
  class:on
  class:ship
  aria-pressed={on}
  disabled={!rock.rollable}
  data-tip={rock.rollable ? undefined : "The game files have no model of it"}
  {onclick}
>
  <span class="n"><b>{oreName(rock.name)}</b>{#if place}<small>{place}</small>{/if}</span>
  <span class="num">{pct(share)}</span>
  <span class="span">
    {#if rock.mass}
      <i style:left="{massAt(rock.mass.min)}%" style:width="{massAt(rock.mass.max) - massAt(rock.mass.min)}%"></i>
      <u style:left="{massAt(rock.mass.mode)}%"></u>
    {/if}
  </span>
  <span class="num most">{rock.mass ? `${kt(rock.mass.mode)} t` : ""}</span>
  {#if ship}
    <span class="split">{#if classes}<ClassBar shares={classes} />{/if}</span>
    <b class="num" class:good={good !== null && good >= 0.75} class:warn={good !== null && good >= 0.4 && good < 0.75} class:bad={good !== null && good < 0.4}
      >{good === null ? "" : pct(good)}</b
    >
  {/if}
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    min-height: 46px;
    padding: 4px 10px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: var(--accent);
  }
  .row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .row:disabled {
    cursor: default;
    background: none;
    color: var(--text-dim);
  }
  .n {
    min-width: 0;
    line-height: 1.35;
  }
  .n b,
  .n small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .most {
    font-size: 0.8125rem;
  }
  .span {
    position: relative;
    height: 14px;
  }
  .span i {
    position: absolute;
    top: 5px;
    height: 4px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue-sand) 55%, transparent);
  }
  .span u {
    position: absolute;
    top: 1px;
    width: 3px;
    height: 12px;
    margin-left: -1px;
    border-radius: 1px;
    background: var(--hue-sand);
  }
  .split {
    display: grid;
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
</style>
