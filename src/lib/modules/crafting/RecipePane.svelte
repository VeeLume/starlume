<script lang="ts">
  // One item's recipe beside the list: the piece and colour, how far your stock
  // goes, what each quality of a material does, what comes out, and the
  // missions that give the blueprint (first of all while you lack it).
  //
  // The qualities picked here explore, and record nothing until Plan, Bookmark
  // or "Save to plan" takes them as the plan's minimum per material. All
  // colours of an item share its recipe (the cook sees to it), so only what is
  // yours and the missions are a colour's own.
  import { untrack } from "svelte";
  import { Button, Segmented, Select } from "@veelume/ui";
  import { Check, Minus, Plus, Target } from "lucide-svelte";
  import type { BlueprintDetailView, BlueprintRowView } from "$lib/bindings";
  import DetailPane, { type PaneFigure } from "$lib/components/browse/DetailPane.svelte";
  import PieceSwitch from "$lib/components/browse/PieceSwitch.svelte";
  import OreCube from "$lib/components/OreCube.svelte";
  import PlanPair from "$lib/components/PlanPair.svelte";
  import { oreHue } from "$lib/ores";
  import { slotMinimums, snapUp } from "$lib/quality";
  import { needOf } from "$lib/recipe";
  import { getRecipe } from "$lib/state/catalog.svelte";
  import { craftingStore, toggleMark } from "$lib/state/crafting.svelte";
  import { planCraft, plansStore, updateCraft } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { colourGrid, colourOf, makerOf, partText, percent, type Family, type PlacedItem, type Way } from "./browse";
  import { lookOf } from "./look";
  import {
    PRESETS,
    classText,
    effectLines,
    fmtAmount,
    fmtTime,
    outcome,
    presetQuality,
    stepsOf,
    stockText,
    timesAll,
    timesCovered,
    type Need,
    type Preset,
  } from "./model";

  let {
    item,
    family: asked = "",
    channel,
    ways,
    onback = undefined,
  }: {
    item: PlacedItem;
    /** A family a link named: the piece to open an armour set on. */
    family?: string;
    channel: string;
    /** Each blueprint's missions; null while they are not there. */
    ways: Map<string, Way[]> | null;
    /** Back to the list, where the recipe stands in its place. */
    onback?: () => void;
  } = $props();

  const WAYS = 6;
  const on = (id: string) => settingsStore.current?.enabled_modules.includes(id) ?? false;

  // ── The blueprint in view ─────────────────────────────────────────────────
  /** Of a family: the planned one, else one that is yours, else the plain one. */
  const best = (f: Family) =>
    f.variants.find((v) => plansStore.holdersOf(v.guid).length) ?? f.variants.find((v) => craftingStore.owns(v.guid)) ?? f.variants[0];
  let guid = $state("");
  // Picked once per item: marking one as yours, or a new reading of your stock,
  // must not change what is shown.
  const key = $derived(item.key);
  $effect.pre(() => {
    void key;
    const named = asked;
    untrack(() => (guid = best(item.families.find((f) => f.key === named) ?? item.lead).guid));
  });
  const wanted = $derived(item.families.find((f) => f.variants.some((v) => v.guid === guid)) ?? item.lead);

  /** What is on screen: an item and its recipe change together, so the last
   *  one stays for the moment the next takes to load. */
  let loaded = $state.raw<{ item: PlacedItem; family: Family; guid: string; detail: BlueprintDetailView } | null>(null);
  let error = $state("");
  const view = $derived.by(() => {
    if (!loaded) return null;
    if (loaded.family.key !== wanted.key) return { item: loaded.item, family: loaded.family, detail: loaded.detail, variant: loaded.family.variants.find((v) => v.guid === loaded!.guid)! };
    return { item, family: wanted, detail: loaded.detail, variant: wanted.variants.find((v) => v.guid === guid) ?? wanted.variants[0] };
  });

  let preset = $state<Preset | null>("Base");
  let qualities = $state.raw<number[]>([]);
  let count = $state(1);
  /** Where the plan goes: a project's id, "" for a plan of its own. */
  let dest = $state("");

  const wantedKey = $derived(wanted.key);
  $effect(() => {
    const c = channel;
    void wantedKey;
    // Its own work reads much that changes later and is no reason to load again.
    untrack(async () => {
      const family = wanted;
      const r = await getRecipe(c, family.variants[0].guid);
      if (family.key !== wanted.key || c !== channel) return;
      if (!r || typeof r === "string") {
        error = r || "This build has no recipe for it.";
        loaded = null;
        return;
      }
      error = "";
      loaded = { item, family, guid, detail: r };
      // A planned one opens on its plan, the first that has it.
      const first = plansStore.holdersOf(guid)[0];
      dest = first?.plan.goal.kind === "project" ? first.plan.id : "";
      count = first?.craft.count ?? 1;
      if (first) toPlan();
      else apply("Base");
    });
  });
  // A click on another colour while its family stays: what the view falls back to.
  $effect(() => {
    if (loaded && loaded.family.key === wanted.key) loaded.guid = guid;
  });

  const variant = $derived(view?.variant ?? null);
  const slots = $derived(view?.detail.slots ?? []);
  const owned = $derived(!!variant && craftingStore.owns(variant.guid));
  const inGame = $derived(!!variant && craftingStore.ownedInGame(variant.guid));
  const look = $derived(lookOf(view?.item.kind ?? ""));

  /** An armour set is picked by piece, then colour; the rest by variant. */
  const piece = $derived(view?.family.shelf.piece ?? "");
  const grid = $derived(view?.item.set ? colourGrid(view.item) : []);
  const colour = $derived(view && variant ? colourOf(view.family, variant) : "");
  const choices = $derived.by(() => {
    if (!view) return [];
    const at = view.item.pieces.findIndex((p) => p.name === piece);
    const of: { name: string; v: BlueprintRowView | null }[] = view.item.set
      ? grid.map((r) => ({ name: r.name, v: r.cells[at] }))
      : view.family.variants.map((v) => ({ name: colourOf(view.family, v), v }));
    return of.flatMap(({ name, v }) => (v ? [{ value: v.guid, label: name, detail: craftingStore.owns(v.guid) ? "yours" : "" }] : []));
  });
  function pickPiece(name: string) {
    const p = view?.item.pieces.find((x) => x.name === name);
    if (!p) return;
    const all = p.families.flatMap((f) => f.variants.map((v) => ({ f, v })));
    const same = all.find(({ f, v }) => colourOf(f, v) === colour);
    guid = (same?.v ?? best(p.families.find((f) => f.variants.some((v) => craftingStore.owns(v.guid))) ?? p.families[0])).guid;
  }

  // ── The plan it has ───────────────────────────────────────────────────────
  const holder = $derived(
    variant ? (plansStore.holdersOf(variant.guid).find((h) => (dest === "" ? h.plan.goal.kind === "craft" : h.plan.id === dest)) ?? null) : null,
  );
  const base = $derived(view?.detail.defaultQuality ?? 500);
  const steps = $derived(slots.map((s) => stepsOf(s, base)));
  /** The plan's minimum per slot, on the qualities there are. */
  const planned = $derived(
    holder ? slotMinimums(holder.craft, slots.length).map((q, i) => snapUp(steps[i], Math.max(q, slots[i].material.minQuality))) : null,
  );
  const changed = $derived(!!holder && !!planned && (count !== holder.craft.count || planned.some((q, i) => q !== qualities[i])));

  function toPlan() {
    if (!holder || !planned) return apply("Base");
    qualities = planned;
    count = holder.craft.count;
    preset = null;
  }
  const savePlan = () => (holder && variant ? updateCraft(holder.plan.id, variant.guid, count, [...qualities]) : Promise.resolve(false));

  // ── Qualities and stock ───────────────────────────────────────────────────
  const filled = $derived(slots.length > 0 && qualities.length === slots.length);
  function apply(next: Preset) {
    preset = next;
    qualities = slots.map((s) => presetQuality(next, s, base, craftingStore.stock, count));
  }
  function setCount(n: number) {
    count = Math.max(1, Math.min(999, Math.round(n) || 1));
    if (preset === "Best in stock") apply(preset);
  }
  function setQuality(i: number, q: number) {
    qualities = qualities.map((x, j) => (j === i ? q : x));
    preset = null;
  }

  const read = $derived(craftingStore.stockRead);
  const needs = $derived<Need[]>(slots.map((s, i) => ({ name: s.material.name, amount: needOf(s.material), quality: qualities[i] ?? 0 })));
  const covers = (i: number, quality: number) =>
    timesCovered(needs.map((n, j) => (j === i ? { ...n, quality } : n)), i, craftingStore.stock) >= count;
  const materials = $derived(
    slots.map((s, i) => {
      const bulk = s.material.scu != null;
      const need = { ...needs[i], amount: needs[i].amount * count };
      const covered = read && covers(i, need.quality);
      return {
        name: s.material.name,
        bulk,
        part: s.name ?? "",
        need: fmtAmount(need.amount, bulk),
        stock: read ? stockText(craftingStore.stock.get(s.material.name), need, covered, bulk) : "",
        covered,
        steps: steps[i].map((q) => ({ q, covered: read && covers(i, q) })),
        lines: effectLines(s, view!.detail.stats, steps[i]),
      };
    }),
  );
  const times = $derived(timesAll(needs, craftingStore.stock));
  const figures = $derived.by<PaneFigure[]>(() => {
    if (!view || !variant) return [];
    const { item } = view;
    const have = materials.filter((m) => m.covered).length;
    const chance = missions.find((w) => w.chance)?.chance;
    return [
      read ? { value: `${times.toLocaleString("en-US")} ${times === 1 ? "craft" : "crafts"}`, label: "from your stock", good: times > 0 } : { value: "Not read", label: "your stock" },
      read ? { value: `${have} of ${materials.length}`, label: "materials in stock" } : { value: String(materials.length), label: materials.length === 1 ? "material" : "materials" },
      ...(variant.craftSeconds == null ? [] : [{ value: fmtTime(variant.craftSeconds * count), label: count > 1 ? `for ${count}` : "to craft" }]),
      item.owned
        ? item.blueprints > 1
          ? { value: `${item.owned} of ${item.blueprints}`, label: item.set ? "blueprints yours" : "variants yours" }
          : { value: "Yours", label: "blueprint" }
        : chance
          ? { value: percent(chance), label: "blueprint a run" }
          : { value: "No", label: "blueprint yet" },
    ];
  });
  const groups = $derived(view && filled ? outcome(view.detail.stats, slots, qualities) : []);
  /** What fills half of a change's bar: the largest there is, or 8 %. */
  const widest = $derived(Math.max(8, ...groups.flatMap((g) => g.lines.map((l) => Math.abs(l.percent)))));

  // ── The missions ──────────────────────────────────────────────────────────
  let every = $state(false);
  $effect(() => {
    void key;
    every = false;
  });
  const missions = $derived(variant ? (ways?.get(variant.guid) ?? []) : []);
  const open = $derived(missions.filter((w) => w.standing === "open").length);
  const missionsNote = $derived(
    !missions.length || missions[0].standing === null ? "" : open ? `${open} of ${missions.length} you can take` : missions.length === 1 ? "you can't take it yet" : `${missions.length}, none you can take yet`,
  );
</script>

{#snippet sub()}
  {#if view && variant}
    <span class="facts">
      {#each [makerOf(variant), partText(view.item), classText(variant)].filter(Boolean) as f (f)}<span>{f}</span>{/each}
    </span>
  {/if}
{/snippet}

{#snippet actions()}
  {#if variant}
    <PlanPair
      plan={holder?.plan}
      add={(parked) => (filled ? planCraft(dest || null, variant.guid, count, [...qualities], parked) : Promise.resolve(false))}
      what="{count} {variant.name} with these qualities"
      blocked={filled ? "" : "Its recipe has no materials"}
      markOff={dest ? "A craft in a project is planned with the project" : ""}
    />
  {/if}
{/snippet}

{#snippet top()}
  {#if view && variant}
    <div class="controls">
      {#if view.item.set && view.item.pieces.length > 1}
        <PieceSwitch pieces={view.item.pieces.map((p) => p.name)} picked={piece} marked={view.item.ownedPieces} mark="yours" onpick={pickPiece} />
      {/if}
      <div class="line">
        {#if choices.length > 1}
          <Select class="variant" label={view.item.set ? "Colour" : "Variant"} options={choices} value={variant.guid} onchange={(g) => (guid = g)} />
        {/if}
        <button
          type="button"
          class="own"
          class:set={owned}
          disabled={inGame}
          aria-pressed={owned}
          data-tip={inGame ? "Yours in the game" : owned ? "You marked this blueprint as yours" : "For one the game's list does not have"}
          onclick={() => void toggleMark("owned", variant.guid)}>{#if owned}<Check size={14} />Yours{:else}Mark as yours{/if}</button
        >
        <span class="grow"></span>
        <span class="count" role="group" aria-label="How many">
          <button type="button" aria-label="One less" disabled={count <= 1} onclick={() => setCount(count - 1)}><Minus size={14} /></button>
          <input inputmode="numeric" value={count} aria-label="How many" onchange={(e) => ((e.currentTarget.value = String(Number(e.currentTarget.value) || count)), setCount(Number(e.currentTarget.value)))} />
          <button type="button" aria-label="One more" onclick={() => setCount(count + 1)}><Plus size={14} /></button>
        </span>
      </div>
      <!-- Where a plan goes is a choice only once there is a project. -->
      {#if on("plans") && plansStore.projects.length}
        <div class="line">
          <span class="dim">Plan it in</span>
          <Select
            class="variant"
            label="Plan it in"
            options={[{ value: "", label: "A plan of its own" }, ...plansStore.projects.map((p) => ({ value: p.id, label: p.name || "Project", group: "Projects" }))]}
            value={dest}
            onchange={(id) => (dest = id)}
          />
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet missionList()}
  <section>
    <h3>
      Missions that give the blueprint{#if missionsNote}<span>{missionsNote}</span>{/if}
    </h3>
    {#if !missions.length}
      <p class="dim">{ways ? "No mission in this build gives it." : "The missions are not loaded."}</p>
    {:else}
      <div class="missions">
        {#each every ? missions : missions.slice(0, WAYS) as w (w.mission)}
          {@const shut = w.standing !== "open" && w.standing !== null}
          <svelte:element this={on("contracts") ? "a" : "div"} class="mission" class:shut href={on("contracts") ? `/contracts?open=${encodeURIComponent(w.mission)}` : undefined}>
            <span class="cell"><span>{w.title}</span><small>{w.faction}</small></span>
            <span class="cell right">
              {#if !owned && w.chance}<b>{percent(w.chance)}</b><small data-tip={shut ? w.note : undefined}>{shut ? w.note : "a run"}</small>
              {:else}<small class:good={w.standing === "open"} data-tip={w.note}>{w.note}</small>{/if}
            </span>
          </svelte:element>
        {/each}
      </div>
      <p class="more">
        {#if missions.length > WAYS}<button type="button" class="link" onclick={() => (every = !every)}>{every ? "Show fewer" : `Show all ${missions.length}`}</button>{/if}
        {#if variant && on("contracts")}<a class="link" href="/contracts?bp={encodeURIComponent(variant.guid)}">Open in Contracts</a>{/if}
      </p>
    {/if}
  </section>
{/snippet}

{#if error}
  <div class="failed"><p class="error">{error}</p></div>
{:else if view && variant}
  <DetailPane
    label={view.item.title}
    title={view.item.set ? view.family.title : view.item.title}
    {sub}
    icon={look.icon}
    hue={look.hue}
    {actions}
    {top}
    {figures}
    of={view.item.key}
    back={onback && { label: "Items", press: onback }}
  >
    {#if !owned}{@render missionList()}{/if}

    <section>
      <h3 class="mats">
        Materials
        <span class="save">
          {#if changed}
            <Button variant="ghost" onclick={toPlan}>Undo</Button>
            <Button variant="primary" onclick={() => void savePlan()}>Save to plan</Button>
          {/if}
        </span>
        <Segmented label="Quality of all" options={PRESETS.map((p) => ({ value: p, label: p }))} value={preset ?? ""} onchange={(p) => apply(p as Preset)} />
      </h3>
      {#each materials as m, i (i)}
        <div class="slot">
          <p>
            <span class="mark"><OreCube hue={oreHue(m.name)} size={m.bulk ? 15 : 11} gem={!m.bulk} /></span><b>{m.name}</b><span class="dim part">{m.part}</span><span class="grow"></span>
            <span class={m.covered ? "good" : "short"}>{m.stock}</span>
            <span class="need"><span class="dim">needs</span> <b>{m.need}</b></span>
          </p>
          {#if m.steps.length}
            <div class="steps" role="group" aria-label="Quality of {m.name}">
              <div class="names" aria-hidden="true">
                <span>Quality</span>
                {#each m.lines as l (l.name)}<span data-tip={l.name}>{l.name}</span>{:else}<span>No effect</span>{/each}
              </div>
              {#each m.steps as s, n (s.q)}
                {@const picked = qualities[i] === s.q}
                <button
                  type="button"
                  class:on={picked}
                  class:has={s.covered}
                  aria-pressed={picked}
                  aria-label="Quality {s.q}{m.lines.map((l) => `, ${l.name} ${l.cells[n].text}`).join('')}{s.covered ? ', in stock' : ''}"
                  onclick={() => setQuality(i, s.q)}
                >
                  <i><u style:height="{5 + (s.q / 1000) * 17}px"></u></i>
                  <span>{s.q}{#if planned?.[i] === s.q}<em data-tip="Your plan's minimum" role="img" aria-label="Your plan's minimum"><Target size={11} /></em>{/if}</span>
                  {#each m.lines as l (l.name)}<small class={l.cells[n].tone}>{l.cells[n].text}</small>{:else}<small></small>{/each}
                </button>
              {/each}
            </div>
          {:else}
            <p class="dim">It has no quality.</p>
          {/if}
        </div>
      {/each}
    </section>

    {#if groups.length}
      <section>
        <h3 class="stat head">Comes out as<span>Not crafted</span><span>Crafted</span><span></span><span>Change</span></h3>
        {#each groups as g (g.name)}
          {#if g.name}<p class="group">{g.name}</p>{/if}
          {#each g.lines as l (l.name)}
            <div class="stat" class:same={!l.change}><span>{l.name}</span><span class="dim">{l.before}</span><b>{l.after}</b><span class="change" aria-hidden="true">{#if l.change}<i class={l.tone} class:down={l.percent < 0} style:width="{(Math.abs(l.percent) / widest) * 50}%"></i>{/if}</span><span class={l.tone}>{l.change}</span></div>
          {/each}
        {/each}
      </section>
    {/if}

    {#if owned}{@render missionList()}{/if}
  </DetailPane>
{:else}
  <div></div>
{/if}

<style>
  p {
    margin: 0;
  }
  .grow {
    flex: 1;
  }
  .dim,
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .short {
    color: var(--warning-text);
  }
  .failed {
    padding: 16px 0;
  }
  .facts span {
    display: inline-block;
    margin-right: 12px;
  }
  /* ── What is picked ── */
  .controls {
    display: grid;
    gap: 10px;
    margin-top: 16px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 32px;
  }
  .line .dim {
    white-space: nowrap;
  }
  .line :global(.variant) {
    flex: 0 1 210px;
    min-width: 0;
  }
  .own {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border-radius: var(--radius);
    background: color-mix(in oklab, var(--foreground) 9%, transparent);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
  }
  .own:hover:not(:disabled, .set) {
    background: color-mix(in oklab, var(--foreground) 15%, transparent);
  }
  .own.set {
    background: color-mix(in oklab, var(--success) 20%, var(--background));
    color: var(--success-text);
  }
  .own:disabled {
    cursor: default;
  }
  .count {
    display: inline-flex;
    align-items: center;
    flex: none;
    height: 32px;
    border-radius: var(--radius);
    background: color-mix(in oklab, var(--foreground) 9%, transparent);
  }
  .count button {
    all: unset;
    display: grid;
    place-items: center;
    width: 30px;
    height: 32px;
    border-radius: var(--radius);
    color: var(--text-dim);
    cursor: pointer;
  }
  .count button:hover:not(:disabled) {
    color: var(--text-strong);
  }
  .count button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .count input {
    all: unset;
    width: 3ch;
    text-align: center;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  button:focus-visible,
  .count input:focus-visible,
  .mission:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  /* ── Materials ── */
  h3.mats {
    align-items: center;
    gap: 6px 12px;
    min-height: 32px;
  }
  /* What is picked is marked in the item's hue, as everywhere on this pane. */
  h3.mats > :global(.vk-control) {
    --accent: color-mix(in oklab, var(--hue) 24%, var(--background));
    --primary-text: var(--foreground);
    --color-primary: var(--foreground);
    border-color: transparent;
  }
  .save {
    flex: 1;
    display: flex;
    justify-content: flex-end;
    gap: 4px;
  }
  .slot + .slot {
    margin-top: 12px;
  }
  .slot > p {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }
  .mark {
    display: grid;
    place-items: center;
    flex: none;
    width: 16px;
  }
  .slot b,
  .stat b,
  .mission b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .slot > p > .good,
  .slot > p > .short {
    font-size: 0.8125rem;
  }
  .part {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .need {
    margin-left: 8px;
    font-size: 0.8125rem;
  }
  .need .dim {
    font-size: inherit;
  }
  /* Each quality is a bar with its number and what it does under it. */
  .steps {
    display: grid;
    grid-template-columns: 84px repeat(8, minmax(0, 1fr));
    column-gap: 2px;
    margin: 2px -3px 0 0;
  }
  .names {
    align-self: end;
    padding-bottom: 4px;
  }
  .names span,
  .steps button > span,
  .steps small {
    display: block;
    height: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.75rem;
    line-height: 16px;
    color: var(--text-dim);
  }
  .steps button {
    all: unset;
    box-sizing: border-box;
    min-width: 0;
    padding: 4px 3px;
    border-radius: var(--radius);
    text-align: center;
    cursor: pointer;
  }
  .steps button:hover {
    background: color-mix(in oklab, var(--hue) 12%, var(--background));
  }
  .steps button.on {
    background: color-mix(in oklab, var(--hue) 24%, var(--background));
  }
  .steps .on > span,
  .steps .on small {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .steps .on .good {
    color: var(--success-text);
  }
  .steps .on .bad {
    color: var(--destructive-text);
  }
  .steps i {
    display: flex;
    align-items: flex-end;
    height: 22px;
    margin-bottom: 3px;
  }
  .steps u {
    width: 100%;
    border-radius: 3px;
    background: color-mix(in oklab, var(--foreground) 14%, transparent);
  }
  .steps .has u {
    background: color-mix(in oklab, var(--success) 50%, var(--background));
  }
  .steps .on u {
    background: color-mix(in oklab, var(--foreground) 62%, var(--background));
  }
  .steps .has.on u {
    background: var(--success);
  }
  em {
    display: inline-block;
    margin-left: 3px;
    vertical-align: -1px;
    color: var(--primary-text);
  }
  /* ── The result ── */
  .stat {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 78px 80px 60px 50px;
    column-gap: 8px;
    align-items: center;
    min-height: 25px;
  }
  .stat > * {
    text-align: right;
    white-space: nowrap;
  }
  .stat > :first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
  }
  .stat > .dim {
    font-size: inherit;
  }
  h3.stat.head {
    display: grid;
    justify-content: normal;
    margin-bottom: 2px;
  }
  h3.stat.head span {
    text-align: right;
    font: 400 0.75rem / 1.4 var(--font-sans);
    color: var(--text-dim);
  }
  .same > :first-child,
  .same b {
    font-weight: 400;
    color: var(--text-dim);
  }
  /* From the middle: to the right for more, to the left for less. */
  .change {
    position: relative;
    align-self: stretch;
  }
  .change::before {
    content: "";
    position: absolute;
    inset: 0 auto 0 50%;
    width: 1px;
    background: color-mix(in oklab, var(--foreground) 24%, transparent);
  }
  .change i {
    position: absolute;
    top: calc(50% - 6px);
    left: 50%;
    height: 12px;
    border-radius: 2px;
    background: var(--muted-foreground);
  }
  .change i.down {
    right: 50%;
    left: auto;
  }
  .change i.good {
    background: var(--success);
  }
  .change i.bad {
    background: var(--destructive);
  }
  .group {
    padding-top: 8px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  /* ── Missions ── */
  .more {
    display: flex;
    gap: 20px;
    padding-top: 4px;
  }
  .missions {
    margin: 0 -8px;
  }
  .mission {
    display: grid;
    grid-template-columns: minmax(0, 1fr) fit-content(50%);
    gap: 0 14px;
    align-items: center;
    height: 42px;
    padding: 0 8px;
    border-radius: var(--radius);
    color: inherit;
    text-decoration: none;
  }
  a.mission:hover {
    background: color-mix(in oklab, var(--hue) 12%, transparent);
  }
  .cell {
    min-width: 0;
  }
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell > span {
    font-weight: 500;
  }
  .mission small.good {
    color: var(--success-text);
  }
  .shut .cell > span,
  .shut b {
    color: var(--text-dim);
  }
  .right {
    text-align: right;
  }
  @container (max-width: 479px) {
    .steps {
      grid-template-columns: 72px repeat(8, minmax(0, 1fr));
    }
    .steps button {
      padding-inline: 0;
    }
    .steps small {
      font-size: 0.6875rem;
    }
    .steps i {
      margin-inline: 3px;
    }
    .stat {
      grid-template-columns: minmax(0, 1fr) 70px 70px 40px 46px;
      column-gap: 6px;
    }
  }
  /* A narrow pane has the qualities in two rows of four. */
  @container (max-width: 439px) {
    .steps {
      grid-template-columns: 84px repeat(4, minmax(0, 1fr));
    }
    .names {
      grid-row: 1;
    }
    .steps button:nth-of-type(4n + 1) {
      grid-column-start: 2;
    }
    .stat {
      grid-template-columns: minmax(0, 1fr) 76px 76px 50px;
      column-gap: 6px;
    }
    .change,
    h3.stat.head span:nth-of-type(3) {
      display: none;
    }
  }
  @container (max-width: 479px) {
    h3.mats > :global(:last-child) {
      flex-basis: 100%;
    }
  }
</style>
