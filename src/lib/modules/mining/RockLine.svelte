<script lang="ts">
  // One rock in the finder's list. By ore: pictures of where it is, the places,
  // and which ore's rock it is when it is another's. At a place: the rock's
  // cube and name. Then the share it is about, its masses in the colours of
  // how the ship does on them, and how many of them the ship cracks.
  import type { AreaRockView, ClassSharesView, ComfortBarView } from "$lib/bindings";
  import { BIN_HUES } from "./comfort";
  import { oreName } from "$lib/ores";
  import { kt, pct } from "./format";
  import OreCube from "$lib/components/OreCube.svelte";
  import { rockHue } from "./ores";
  import PlacePicture from "./PlacePicture.svelte";
  import type { Picture } from "./places";

  let {
    rock,
    where,
    pictures,
    of = "",
    share,
    classes,
    bars,
    main,
    on,
    onclick,
  }: {
    rock: AreaRockView;
    /** Every place of it, by ore; none at a place. */
    where: string;
    pictures: Picture[];
    /** The ore the list is of; none at a place. */
    of?: string;
    share: number;
    /** How the ship does, when there is one and it is worked out. */
    classes: ClassSharesView | null;
    bars: ComfortBarView[] | null;
    /** The ore there is most of in it. */
    main: string;
    on: boolean;
    onclick: () => void;
  } = $props();

  /** Pictures beside each other before they say nothing more. */
  const PICTURES = 3;
  const good = $derived(classes ? classes.easy + classes.manageable : null);
  const name = $derived(oreName(rock.name));
  const hue = $derived(rockHue(name, main));
  // "L2-C" never breaks at its hyphen (a word joiner on both sides).
  const whole = $derived(where.replaceAll("-", "\u2060-\u2060"));
  const places = $derived.by(() => {
    const list = whole.split(", ");
    return list.length > 4 ? `${list.slice(0, 3).join(", ")} and ${list.length - 3} more` : whole;
  });
  const chart = $derived.by(() => {
    if (!bars) return null;
    const all = bars.map((b) => b.counts.reduce((t, n) => t + n, 0));
    const top = Math.max(1, ...all);
    return bars.map((b, i) => ({
      height: all[i] ? Math.max(5, (all[i] / top) * 100) : 2,
      hue: all[i] ? BIN_HUES[b.counts.indexOf(Math.max(...b.counts))] : "var(--muted)",
    }));
  });
  const masses = $derived(rock.mass ? `${kt(rock.mass.min)} to ${kt(rock.mass.max)} t, most often ${kt(rock.mass.mode)} t` : "");
</script>

<button
  type="button"
  class="row"
  class:place={!of}
  class:on
  style:--ore={hue}
  aria-pressed={on}
  disabled={!rock.rollable}
  data-tip={rock.rollable ? undefined : "The game files have no model of it"}
  {onclick}
>
  <span class="look">
    {#if of}{#each pictures.slice(0, PICTURES) as p (p.id)}<PlacePicture picture={p} size={52} />{/each}{:else}<OreCube {hue} size={34} />{/if}
  </span>
  <span class="n">
    <b data-tip={of && places !== whole ? whole : undefined}>{of ? places : name}</b>
    {#if of && name !== of}<small class="in"><OreCube {hue} size={13} />In {name} rocks</small>{/if}
  </span>
  <span class="share"><b>{pct(share)}</b><small>{of || "of the rocks"}</small></span>
  <span class="zone" data-tip={masses || undefined}>
    {#if chart}
      {#each chart as c, i (i)}<i style:height="{c.height}%" style:--hue={c.hue}></i>{/each}
    {:else if rock.mass}
      <span><b>{kt(rock.mass.mode)} t</b><small>{kt(rock.mass.min)} to {kt(rock.mass.max)} t</small></span>
    {/if}
  </span>
  <span class="crack">
    {#if good !== null}<b class={good >= 0.75 ? "good" : good >= 0.4 ? "warn" : "bad"}>{pct(good)}</b><small>you crack</small>{/if}
  </span>
</button>

<style>
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 108px minmax(0, 1fr) 76px 170px 66px;
    gap: 0 14px;
    align-items: center;
    width: 100%;
    height: 78px;
    padding: 0 14px 0 8px;
    border-radius: 10px;
    cursor: pointer;
  }
  .row.place {
    grid-template-columns: 48px minmax(0, 1fr) 76px 170px 66px;
    height: 64px;
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: color-mix(in oklab, var(--ore) 14%, var(--background));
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
  .look {
    display: flex;
  }
  .place .look {
    justify-content: center;
  }
  .look > :global(* + *) {
    margin-left: -24px;
  }
  .n {
    min-width: 0;
    line-height: 1.4;
  }
  .n b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .in {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .share b {
    font-size: 1rem;
  }
  .zone {
    display: flex;
    align-items: flex-end;
    gap: 1px;
    height: 44px;
  }
  .zone > span {
    align-self: center;
  }
  .zone i {
    flex: 1;
    border-radius: 1px 1px 0 0;
    background: color-mix(in srgb, var(--hue) 85%, transparent);
  }
  .crack {
    text-align: right;
  }
  .crack b {
    font-size: 1.25rem;
    line-height: 1.15;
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
  /* A narrower list drops the masses first, then the pictures. */
  @container rows (max-width: 699px) {
    .row {
      grid-template-columns: 108px minmax(0, 1fr) 76px 66px;
    }
    .row.place {
      grid-template-columns: 48px minmax(0, 1fr) 76px 66px;
    }
    .zone {
      display: none;
    }
  }
  @container rows (max-width: 479px) {
    .row {
      grid-template-columns: minmax(0, 1fr) 76px 66px;
    }
    .row:not(.place) .look {
      display: none;
    }
  }
</style>
