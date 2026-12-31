<script lang="ts">
  // What would make the rock easier: the gadgets and crew that clearly do,
  // three at most, each with what the clean cracks would come to. What is on
  // the rock already stands first, to take it off again. All the others are
  // one click away, a line each: the name and the clean cracks with it. What
  // a gadget does to the rock and what a crew brings is in the hover card.
  import { Switch } from "@veelume/ui";
  import { Puzzle, UserPlus, X } from "lucide-svelte";
  import type { EvalView, LaserInputView, LoadoutView, MiningCatalogView, MiningReportView, YourSetupView } from "$lib/bindings";
  import { addSupport, miningStore, removeSupport, setCrewOff, setLoadout } from "$lib/state/mining.svelte";
  import OutcomeBar from "./OutcomeBar.svelte";
  import { fxOf, laserShort, moduleHue, moduleShort } from "./format";
  import type { PartTipState, TipPart } from "./hovercard.svelte";

  let {
    catalog,
    loadout,
    report,
    yours,
    tip,
  }: { catalog: MiningCatalogView; loadout: LoadoutView; report: MiningReportView; yours: YourSetupView; tip: PartTipState } = $props();

  /** Clean cracks in percent points that are worth another part. */
  const WORTH = 5;
  const MOST = 3;

  const laserById = $derived(new Map(catalog.lasers.map((l) => [l.id, l])));
  const moduleById = $derived(new Map(catalog.modules.map((m) => [m.id, m])));
  const gadgetById = $derived(new Map(catalog.gadgets.map((g) => [g.id, g])));
  const saved = $derived(miningStore.state?.saved ?? []);

  /** The last one firing cannot stop. */
  const last = $derived(loadout.lasers.filter((l) => !l.off).every((l, _, all) => l.crew === all[0].crew));

  const share = (v: EvalView | null | undefined) => (v?.difficulty ? Math.round(v.difficulty.controlled * 100) : 0);
  const clean = (v: EvalView | null | undefined) => (v?.difficulty ? `${share(v)}%` : "None");
  const now = $derived(share(yours.eval));

  const gadgets = $derived(
    report.gadgets.map((g) => {
      const info = g.gadget ? (gadgetById.get(g.gadget) ?? null) : null;
      return {
        key: `g${g.gadget ?? ""}`,
        crew: false,
        on: g.gadget === loadout.gadget,
        name: info?.name ?? "No gadget",
        info,
        tip: info ? ({ title: info.name, fx: fxOf(info.modifiers) } satisfies TipPart) : null,
        eval: g.eval,
        pick: () => void setLoadout({ ...loadout, gadget: g.gadget }),
        off: () => void setLoadout({ ...loadout, gadget: null }),
      };
    }),
  );
  const aboard = $derived([...new Set(loadout.lasers.flatMap((l) => (l.crew ? [l.crew] : [])))]);
  /** What a crew brings: its lasers with their modules. */
  const brings = (title: string, detail: string, lasers: LaserInputView[]): TipPart => ({
    title,
    detail,
    lasers: lasers.map((l) => ({
      name: laserShort(laserById.get(l.laser)?.name ?? "Unknown laser"),
      modules: l.modules.flatMap((id) => {
        const m = id ? moduleById.get(id) : null;
        return m ? [{ name: moduleShort(m.name), hue: moduleHue(fxOf(m.modifiers, m.powerMultiplier)) }] : [];
      }),
    })),
  });
  const crew = $derived([
    ...aboard.map((id) => {
      const s = saved.find((x) => x.id === id);
      const lasers = loadout.lasers.filter((l) => l.crew === id);
      const who = s?.owner ?? lasers[0]?.who ?? "Crew";
      return { key: `c${id}`, crew: true, on: true, name: who, ship: s?.name ?? "", tip: brings(who, s?.name ?? "", lasers), eval: yours.eval as EvalView | null, pick: () => void removeSupport(id, who), off: () => void removeSupport(id, who), id, fires: lasers.some((l) => !l.off) };
    }),
    ...saved
      .filter((s) => s.owner !== null && !aboard.includes(s.id))
      .map((s) => ({
        key: `c${s.id}`,
        crew: true,
        on: false,
        name: s.owner ?? "",
        ship: s.name,
        tip: brings(s.owner ?? "", s.name, s.loadout.lasers),
        eval: report.crew.find((c) => c.id === s.id)?.eval ?? null,
        pick: () => void addSupport(s.id),
        off: () => {},
        id: s.id,
        fires: false,
      }))
      .sort((a, b) => share(b.eval) - share(a.eval)),
  ]);

  const used = $derived([
    ...gadgets.filter((g) => g.on && g.info).map((g) => ({ ...g, id: "", fires: true })),
    ...crew.filter((c) => c.on),
  ]);
  const better = $derived(
    [...gadgets.filter((g) => g.info), ...crew]
      .filter((x) => !x.on && x.eval && share(x.eval) - now >= WORTH)
      .sort((a, b) => share(b.eval) - share(a.eval))
      .slice(0, MOST),
  );
  let all = $state(false);
</script>

{#snippet outcome(e: EvalView | null, on: boolean)}
  {@const diff = share(e) - now}
  <OutcomeBar d={e?.difficulty ?? null} height={6} />
  <span class="v" class:up={!on && diff > 0} class:less={!on && diff < 0}>{e ? clean(e) : ""}</span>
{/snippet}

{#if all}
  <section>
    <h3>Gadget<span class="cap">clean cracks</span></h3>
    {#each gadgets as g (g.key)}
      <button type="button" class="row" class:on={g.on} aria-pressed={g.on} {@attach tip.for(g.tip)} onclick={g.pick}>
        <b>{g.name}</b>
        {@render outcome(g.eval, g.on)}
      </button>
    {/each}
  </section>
  {#if crew.length}
    <section>
      <h3>Crew</h3>
      {#each crew as c (c.key)}
        <button type="button" class="row" class:on={c.on} aria-pressed={c.on} {@attach tip.for(c.tip)} onclick={c.pick}>
          <span class="who"><b>{c.name}</b>{#if c.ship}<small>{c.ship}</small>{/if}</span>
          {@render outcome(c.eval, c.on)}
        </button>
      {/each}
    </section>
  {/if}
{:else if used.length || better.length}
  <section>
    <h3>{better.length ? "Makes it easier" : "On the rock with you"}</h3>
    {#each used as u (u.key)}
      <div class="card on" {@attach tip.for(u.tip)}>
        <i class:crew={u.crew}>{#if u.crew}<UserPlus size={18} />{:else}<Puzzle size={18} />{/if}</i>
        <span class="n"><b>{u.name}</b><small>{u.crew ? (u.fires ? "Fires" : "Holds fire") : "Is on the rock"}</small></span>
        {#if u.crew}<Switch checked={u.fires} disabled={u.fires && last} label="{u.name} fires" onchange={(on) => void setCrewOff(u.id, !on)} />{/if}
        <button type="button" class="x" data-tip="Take {u.name} off the rock" aria-label="Take {u.name} off the rock" onclick={u.off}><X size={16} /></button>
      </div>
    {/each}
    {#each better as b (b.key)}
      <button type="button" class="card" aria-label="{b.crew ? `Bring ${b.name} along` : `Put ${b.name} on the rock`}: {now}% clean cracks become {share(b.eval)}%" {@attach tip.for(b.tip)} onclick={b.pick}>
        <i class:crew={b.crew}>{#if b.crew}<UserPlus size={18} />{:else}<Puzzle size={18} />{/if}</i>
        <span class="n"><b>{b.name}</b><small>{b.crew ? "Joins you" : "On the rock"}</small></span>
        <strong>{share(b.eval)}%</strong>
        <span class="to"><u style:width="{now}%"></u><s style:width="{share(b.eval) - now}%"></s></span>
      </button>
    {/each}
  </section>
{:else}
  <p>{now >= 99 ? "No gadget or crew needed" : "No gadget or crew helps here"}</p>
{/if}
<button type="button" class="link" aria-expanded={all} onclick={() => (all = !all)}>{all ? "Only what helps" : "All gadgets and crew"}</button>

<style>
  section {
    padding-top: 24px;
    font-variant-numeric: tabular-nums;
  }
  h3 {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin: 0 0 8px;
  }
  p {
    margin: 0;
    padding-top: 24px;
    color: var(--text-dim);
  }
  .cap {
    margin-right: 10px;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -1px;
  }
  .card {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: 0 12px;
    align-items: center;
    width: 100%;
    margin-bottom: 8px;
    padding: 12px;
    border-radius: 10px;
    background: var(--card);
  }
  button.card:hover {
    background: var(--secondary-hover);
  }
  .card.on {
    background: var(--accent);
  }
  i {
    --hue: var(--hue-apricot);
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--radius);
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  i.crew {
    --hue: var(--hue-sky);
  }
  strong {
    font-size: 1.25rem;
    font-weight: var(--weight-semibold);
    color: var(--success-text);
  }
  .to {
    grid-column: 1 / -1;
    display: flex;
    height: 6px;
    margin-top: 10px;
    border-radius: 3px;
    overflow: hidden;
    background: var(--muted);
  }
  .to u {
    background: color-mix(in srgb, var(--success) 45%, transparent);
  }
  .to s {
    background: var(--success);
  }
  .card.on {
    display: flex;
  }
  .card.on .n {
    flex: 1;
  }
  .x {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    color: var(--text-dim);
  }
  .x:hover {
    background: var(--secondary);
    color: var(--text);
  }
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 56px 42px;
    gap: 0 10px;
    align-items: center;
    width: 100%;
    height: 34px;
    padding: 0 10px 0 6px;
    border-radius: var(--radius);
  }
  .row b,
  .row small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row b {
    font-weight: 400;
  }
  .row.on b {
    font-weight: var(--weight-semibold);
  }
  .who {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }
  .who b {
    flex: none;
    max-width: 70%;
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: var(--accent);
  }
  .n {
    min-width: 0;
    line-height: 1.35;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  .n b,
  .n small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .v {
    text-align: right;
    font-weight: var(--weight-semibold);
  }
  .up {
    color: var(--success-text);
  }
  .less {
    font-weight: 400;
    color: var(--text-dim);
  }
  .link {
    margin-top: 12px;
    color: var(--primary-text);
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
