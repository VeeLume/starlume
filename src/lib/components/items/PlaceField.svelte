<script lang="ts">
  // The place the list is of: everywhere, or a place with its storage and its
  // hangar. Opens an overview of all of them, a column for each planet in the
  // order they have around their star. What the numbers count is the kind
  // picked beside it, so the two hold together.
  import type { Component } from "svelte";
  import { Popup, SearchField } from "@veelume/ui";
  import { MapPin, User, X } from "lucide-svelte";
  import Chevron from "$lib/components/Chevron.svelte";
  import { fmtN, plural } from "$lib/catalog/model";
  import { bySystem, findSpots, pickedPlace, type Heavens, type Spot } from "./model/places";
  import { areaLook } from "./itemsView";

  let {
    spots,
    sky,
    at,
    count,
    onpick,
  }: {
    spots: Spot[];
    sky: Heavens;
    /** The picked place's id, or an area's; "" is everywhere. */
    at: string;
    /** How many of what the list shows are there. */
    count: (id: string) => number;
    onpick: (at: string) => void;
  } = $props();

  let open = $state(false);
  let q = $state("");
  const close = () => (open = false);
  function toggle() {
    q = "";
    open = !open;
  }
  function pick(id: string) {
    close();
    onpick(id);
  }

  const picked = $derived(pickedPlace(spots, at));
  const now = $derived(!picked ? { icon: MapPin, hue: "var(--muted-foreground)" } : picked.area || picked.spot.areas.length === 1 ? areaLook((picked.area ?? picked.spot.areas[0]).kind) : { icon: MapPin, hue: "var(--hue-sky)" });
  const Icon = $derived(now.icon as Component<{ size?: number }>);
  const under = $derived(!picked ? plural(spots.filter((s) => s.system || s.areas[0].kind === "carried").length, "place") : (picked.area?.name ?? picked.spot.areas.map((a) => a.name).filter(Boolean).join(" and ").replace("and H", "and h")));

  const found = $derived(open ? findSpots(spots, q) : []);
  const systems = $derived(bySystem(found, sky));
  const you = $derived(found.filter((s) => s.areas[0].kind === "carried"));
  const rest = $derived(found.filter((s) => !s.system && s.areas[0].kind !== "carried"));
  /** In the order they are drawn: Enter takes the first. */
  const first = $derived(q.trim() ? (you[0] ?? systems[0]?.columns[0].spots[0] ?? rest[0] ?? null) : null);
  const focus = (el: HTMLElement) => el.setAttribute("data-popup-focus", "");
</script>

{#snippet entry(s: Spot)}
  {@const n = count(s.id)}
  {@const held = s.areas.filter((a) => a.name && count(a.id))}
  {@const only = held.length === 1 ? held[0] : s.areas.length === 1 ? s.areas[0] : null}
  <li class:on={s.id === at} class:first={s === first} class:nil={!n}>
    <button type="button" class="whole" aria-label="{s.name}, {n}" aria-pressed={s.id === at} onclick={() => pick(s.id)}></button>
    <span class="name" data-tip={s.rest ? `${s.name} ${s.rest}` : s.moon ? `${s.name} on ${s.moon}` : undefined}>{s.name}</span>
    <b>{fmtN(n)}</b>
    <small>
      {#if held.length > 1}
        {#each held as a (a.id)}
          <button type="button" class:on={a.id === at} aria-pressed={a.id === at} onclick={() => pick(a.id)}>{a.name} {fmtN(count(a.id))}</button>
        {/each}
      {:else if s.moon}<span>{s.moon}</span>
      {:else if only?.name}<span>{only.name}</span>{/if}
    </small>
  </li>
{/snippet}

{#snippet plain(icon: unknown, hue: string, name: string, id: string)}
  {@const Mark = icon as Component<{ size?: number }>}
  <button type="button" class="plain" class:on={id === at} class:nil={!count(id)} aria-pressed={id === at} style:--hue={hue} onclick={() => pick(id)}><Mark size={16} /><span>{name}</span><b>{fmtN(count(id))}</b></button>
{/snippet}

<div class="field" style:--hue={now.hue}>
  <button type="button" class="now" class:set={!!picked} aria-haspopup="dialog" aria-expanded={open} aria-label="Place: {picked ? `${picked.spot.name} ${under}` : 'everywhere'}" onclick={toggle}>
    <span class="icon"><Icon size={16} /></span>
    <span class="what"><b>{picked?.spot.name ?? "Everywhere"}</b><small>{under}</small></span>
    {#if !picked}<Chevron {open} size={16} />{/if}
  </button>
  {#if picked}<button type="button" class="clear" aria-label="Everywhere again" data-tip="Everywhere again" onclick={() => pick("")}><X size={15} /></button>{/if}

  <Popup {open} onclose={close} label="Places" class="place-overview">
    <div class="top">
      <SearchField
        {@attach focus}
        placeholder="Find a place, a planet or a system"
        value={q}
        onsearch={(t) => (q = t)}
        onkeydown={(e) => {
          if (e.key === "Enter" && first) pick(first.id);
        }}
      />
      {@render plain(MapPin, "var(--muted-foreground)", "Everywhere", "")}
      {#each you as s (s.id)}{@render plain(User, "var(--hue-apricot)", s.name, s.id)}{/each}
    </div>
    <div class="systems">
      {#each systems as y (y.name)}
        <section>
          <h3>{y.name}</h3>
          <div class="planets">
            {#each y.columns as c (c.name)}
              {@const hue = sky.hue(y.name, c.name)}
              <div>
                {#if c.name || y.columns.length > 1}<h4>{#if hue}<i style:background="var({hue})"></i>{/if}{c.name || "Elsewhere"}</h4>{/if}
                <ul>{#each c.spots as s (s.id)}{@render entry(s)}{/each}</ul>
              </div>
            {/each}
          </div>
        </section>
      {/each}
      {#if rest.length}
        <section>
          <h3>No place</h3>
          <div class="planets">{#each rest as s (s.id)}<ul>{@render entry(s)}</ul>{/each}</div>
        </section>
      {/if}
      {#if !found.length}<p>None of your places is called that.</p>{/if}
    </div>
  </Popup>
</div>

<style>
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .field {
    position: relative;
    margin-bottom: 10px;
    font-size: 0.875rem;
    line-height: 1.3;
    font-variant-numeric: tabular-nums;
  }
  .now {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) 16px;
    gap: 0 10px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    background: var(--secondary);
  }
  .now:hover {
    background: var(--accent);
  }
  .now.set {
    background: color-mix(in oklab, var(--hue) 22%, var(--background));
  }
  .now.set:hover {
    background: color-mix(in oklab, var(--hue) 30%, var(--background));
  }
  .icon {
    display: grid;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .what > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .clear {
    position: absolute;
    top: 7px;
    right: 5px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius);
  }
  .clear:hover {
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
  }

  /* The overview lies over the list, which it dims. */
  .field :global(.place-overview) {
    display: flex;
    flex-direction: column;
    width: min(920px, calc(100vw - 32px));
    max-height: 78vh;
    border-radius: 12px;
    box-shadow:
      0 18px 44px rgb(0 0 0 / 0.5),
      0 0 0 100vmax rgb(0 0 0 / 0.3);
  }
  .top {
    position: sticky;
    top: 0;
    z-index: 1;
    display: grid;
    grid-template-columns: minmax(0, 1fr) repeat(2, 190px);
    gap: 8px;
    padding: 12px 12px 10px;
    background: var(--popover);
  }
  .plain {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 0 10px;
    align-items: center;
    height: var(--control, 32px);
    padding: 0 10px;
    border-radius: var(--radius);
  }
  .plain > :global(svg) {
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .plain > span {
    font-weight: 500;
  }
  .plain:hover {
    background: var(--secondary);
  }
  .plain.on {
    background: color-mix(in oklab, var(--hue) 22%, var(--popover));
  }
  .systems {
    padding: 0 12px 14px;
  }
  section + section {
    margin-top: 10px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  h3 {
    margin: 2px 10px 6px;
    font: 700 1.125rem / 1.3 var(--font-display);
    color: var(--text-strong);
  }
  .planets {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px 8px;
    align-items: start;
  }
  h4 {
    display: flex;
    align-items: center;
    gap: 7px;
    margin: 0 10px 2px;
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    color: var(--text-dim);
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0 10px;
    align-content: center;
    align-items: baseline;
    height: 42px;
    padding: 0 10px;
    border-radius: var(--radius);
  }
  li:hover {
    background: var(--secondary);
  }
  li.on {
    background: color-mix(in oklab, var(--hue-sky) 22%, var(--popover));
  }
  li.first {
    box-shadow: inset 0 0 0 1px var(--primary);
  }
  .nil {
    color: var(--text-faint);
  }
  .nil small {
    color: inherit;
  }
  .whole {
    position: absolute;
    inset: 0;
    border-radius: var(--radius);
  }
  .name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li > small {
    grid-column: 1 / -1;
    display: flex;
    gap: 12px;
    min-height: 1.3em;
    white-space: nowrap;
  }
  li > small button {
    position: relative;
    text-decoration: underline;
    text-decoration-color: color-mix(in oklab, currentColor 40%, transparent);
    text-underline-offset: 3px;
  }
  li > small button:hover,
  li > small button.on {
    color: var(--text-strong);
  }
  p {
    margin: 0;
    padding: 20px 10px;
    color: var(--text-dim);
  }
  @media (max-width: 900px) {
    .planets {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .top {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .top > :global(:first-child) {
      grid-column: 1 / -1;
    }
  }
</style>
