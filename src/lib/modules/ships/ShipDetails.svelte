<script lang="ts">
  // The ship's own stats over its expanded holo: how it flies on the left,
  // what it is built like on the right, the ship in the free middle, and the
  // empty parts let the pointer through to it. What changes with parts and
  // pips is on Build. The bar above stays, so switching hull or loadout keeps
  // this open.
  import { cubicOut } from "svelte/easing";
  import type { ShipPageView, ShipRowView } from "$lib/bindings";
  import { shipLook } from "$lib/catalog/look";
  import { plural } from "$lib/catalog/model";
  import AccelRose from "./AccelRose.svelte";
  import GetShip from "./GetShip.svelte";
  import QtChart from "./QtChart.svelte";
  import { figuresOfPage, KIND_NAME, KINDS, type Kind } from "./model/fight";
  import { shipKind } from "./model/list";
  import { armourOf } from "./model/targets";
  import { crewParts } from "./seats";

  let {
    page,
    row,
    name,
    from,
    onclose,
  }: {
    page: ShipPageView;
    row: ShipRowView | null;
    name: string;
    /** The holo card's place: what this grows out of and shrinks back into. */
    from: HTMLElement | undefined;
    onclose: () => void;
  } = $props();

  const s = $derived(page.summary);
  const f = $derived(figuresOfPage(page));
  const hue = $derived(shipLook(row ? shipKind(row) : "").hue);

  const n = (v: number | null | undefined, d = 0) => (v == null ? "–" : v.toLocaleString("en-US", { maximumFractionDigits: d }));
  const pct = (v: number | null | undefined, none = 1) => `${Math.round((v ?? none) * 100)}%`;

  /** What its shields, armour and hull do to a hit. */
  const defence = $derived([
    { label: "Shield resistance", tip: "Damage the shields cancel", of: (k: Kind) => pct(f.shieldResistance?.[k], 0) },
    { label: "Through the shields", tip: "Damage that hits the hull while shields are up", of: (k: Kind) => pct(1 - (f.shieldAbsorption?.[k] ?? 1)) },
    { label: "Armour", tip: "Weaker shots do no damage", of: (k: Kind) => n(armourOf(f, k)) },
    { label: "Armour damage", tip: "Damage the armour takes from a hit", of: (k: Kind) => pct(s.armor?.durability?.[k]) },
    { label: "Hull damage", tip: "Damage taken once a shot is through the armour", of: (k: Kind) => pct(f.hullDamage?.[k]) },
  ]);

  /** Reveals the sheet from the card's rectangle; nothing is resized, so
   *  the charts stand still while it opens. */
  function grow(node: HTMLElement, card: HTMLElement | undefined) {
    if (!card || matchMedia("(prefers-reduced-motion: reduce)").matches) return { duration: 0 };
    const a = card.getBoundingClientRect();
    const b = node.getBoundingClientRect();
    const edges = [a.top - b.top, b.right - a.right, b.bottom - a.bottom, a.left - b.left];
    return {
      duration: 200,
      easing: cubicOut,
      css: (t: number) => `clip-path: inset(${edges.map((e) => `${(e * (1 - t)).toFixed(1)}px`).join(" ")} round var(--radius-lg))`,
    };
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Escape" && !e.defaultPrevented) onclose();
  }
</script>

<svelte:window onkeydown={key} />

{#snippet line(label: string, value: string, unit = "", tip: string | undefined = undefined)}
  <div class="line" data-tip={tip}><span>{label}</span><b>{value}{#if unit}<small>{unit}</small>{/if}</b></div>
{/snippet}

<div class="sheet" role="region" aria-label="Ship stats" style:--hue={hue} transition:grow={from}>
  <div class="panel flies">
    {#if s.flight}
      {@const t = s.flight}
      <section>
        <h3>Flight</h3>
        <dl>
          <div><dd>{n(t.scmSpeed)}</dd><dt>m/s in combat</dt></div>
          <div><dd>{n(t.boostForward)}</dd><dt>m/s boosted</dt></div>
          <div><dd>{n(t.navSpeed)}</dd><dt>m/s top speed</dt></div>
        </dl>
      </section>
      <section>
        <h3>Acceleration in G<span class="key"><i></i>Normal<i class="dashed"></i>Boosted</span></h3>
        <AccelRose normal={t.acceleration} boosted={t.accelerationBoosted} />
      </section>
      <section>
        <h3>Turning</h3>
        <div class="turn">
          <span>Degrees per second</span><span>Pitch</span><span>Yaw</span><span>Roll</span>
          <span class="of">Normal</span>{#each t.rotation as v, i (i)}<b>{n(v)}</b>{/each}
          <span class="of">Boosted</span>{#each t.rotationBoosted as v, i (i)}<b class="boosted">{n(v)}</b>{/each}
        </div>
      </section>
    {/if}
    {#if s.quantum}
      <section>
        <h3>Quantum travel</h3>
        <QtChart drive={s.quantum} />
      </section>
    {/if}
  </div>
  <div class="id">
    <h1>{name}</h1>
    <p>{#each [row?.manufacturer, row?.role].filter(Boolean) as m (m)}<span>{m}</span>{/each}</p>
  </div>
  <div class="panel built">
    <section>
      <h3>Structure</h3>
      {@render line("Hull HP", n(f.vitalHealth), "", "Vital parts only")}
      {@render line("All parts", n(s.hullHealth), "HP")}
      {#if s.hull.dimensions}
        {@const [wide, long, high] = s.hull.dimensions}
        {@render line("Length, width, height", `${n(long, 1)} × ${n(wide, 1)} × ${n(high, 1)}`, "m")}
      {/if}
      {#if s.flight}{@render line("Mass", n(s.flight.mass / 1000), "t")}{/if}
    </section>
    <section>
      <h3>Defence</h3>
      <div class="def head"><span></span>{#each KINDS as k (k)}<span>{KIND_NAME[k]}</span>{/each}</div>
      {#each defence as d (d.label)}<div class="def" data-tip={d.tip}><span>{d.label}</span>{#each KINDS as k (k)}<b>{d.of(k)}</b>{/each}</div>{/each}
      {@render line("Shield HP", n(f.shieldHealth))}
      {#if s.armor}{@render line("Armour HP", n(s.armor.health))}{/if}
      {#if s.shield}
        {@render line("Recharge after a hit", n(s.shield.damagedDelay, 1), "s")}
        {@render line("Recharge once down", n(s.shield.downedDelay, 1), "s")}
      {/if}
    </section>
    <section>
      <h3>Fuel and cargo</h3>
      {#if s.flight}{@render line("Hydrogen", n(s.flight.hydrogenCapacity, 1), "SCU")}{/if}
      {#if s.quantum}{@render line("Quantum fuel", n(s.quantum.fuelCapacity, 1), "SCU")}{/if}
      {#if s.storage}{@render line("Cargo", n(s.storage.cargo), "SCU")}{/if}
    </section>
    <section>
      <h3>Crew<span>{plural(s.crew.crew, "seat")}</span></h3>
      <ul>{#each crewParts(s.crew) as c (c)}<li>{c}</li>{/each}</ul>
    </section>
    <GetShip ship={page.ship} />
  </div>
</div>

<style>
  /* The side columns' width is known to the holo's camera (ShipHolo). */
  .sheet {
    position: absolute;
    inset: 0 0 auto;
    z-index: 10;
    min-height: 100%;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 420px minmax(0, 1fr) 420px;
    grid-template-areas: "flies id built";
    gap: 16px;
    align-items: start;
    padding: 12px;
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  .panel {
    min-width: 0;
    padding: 16px 20px;
    border-radius: 12px;
    background: color-mix(in srgb, color-mix(in oklab, var(--hue) 9%, var(--background)) 90%, transparent);
    pointer-events: auto;
  }
  .flies {
    grid-area: flies;
  }
  .built {
    grid-area: built;
  }
  /* Under the way back (ShipHolo). */
  .id {
    grid-area: id;
    margin-top: 32px;
    text-align: center;
  }
  /* Too narrow for a free middle: the ship on top (ShipHolo), then the name
   * over the two columns. */
  @container (width < 1400px) {
    .sheet {
      padding-top: calc(55vh + 16px);
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      grid-template-areas:
        "id id"
        "flies built";
    }
    .id {
      margin-top: 0;
    }
  }
  .panel :global(section + section) {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid color-mix(in oklab, var(--hue) 20%, transparent);
  }
  .panel :global(h3) {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin: 0 0 6px;
  }
  h3 span {
    color: var(--text-strong);
  }
  h1 {
    margin: 0;
    font: 700 1.625rem / 1.12 var(--font-display);
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
    text-wrap: balance;
  }
  p {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0 14px;
    margin: 5px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin: 0;
  }
  dd {
    margin: 0;
    font-size: 1.4375rem;
    line-height: 1.2;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .key {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  .key i {
    width: 16px;
    border-top: 2px solid var(--hue-teal);
  }
  .key .dashed {
    margin-left: 8px;
    border-top-style: dashed;
  }
  .turn {
    display: grid;
    grid-template-columns: minmax(0, 1fr) repeat(3, 3.5rem);
    gap: 3px 8px;
  }
  .turn > :not(:nth-child(4n + 1)) {
    text-align: right;
  }
  .turn > span {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .turn > .of {
    font-size: inherit;
    color: inherit;
  }
  .line,
  .def {
    display: grid;
    align-items: baseline;
    gap: 8px;
    min-height: 25px;
  }
  .line {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .def {
    grid-template-columns: minmax(0, 1fr) 5rem 5rem;
  }
  .def > :not(:first-child) {
    text-align: right;
  }
  .head {
    min-height: 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .boosted {
    color: color-mix(in oklab, var(--hue-teal) 80%, var(--foreground));
  }
  b small {
    margin-left: 4px;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
</style>
