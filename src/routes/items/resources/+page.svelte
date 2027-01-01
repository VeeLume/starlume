<script lang="ts">
  // Your materials, each with every quality you have of it. Two qualities of
  // one ore are two things and never stand as one amount.
  //
  // Links from outside: `?sel=` names a stack by its tree id, `?q=` a search.
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { Box, Gem, Hand, Layers, Star } from "lucide-svelte";
  import { fmtN, plural, wordsOf } from "$lib/catalog/model";
  import OwnedKinds from "$lib/components/items/OwnedKinds.svelte";
  import OwnedPage from "$lib/components/items/OwnedPage.svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import { ownedBrowse } from "$lib/components/items/browse";
  import { GOOD_QUALITY } from "$lib/components/items/itemsView";
  import { isBulk } from "$lib/components/items/model/classify";
  import { grouped, searchText } from "$lib/components/items/model/owned";
  import { atText, isAt, pickedPlace } from "$lib/components/items/model/places";
  import { QUALITY_STEPS, RESOURCE_SORTS, groupMaterials, materialKey, materials, scu, type Material } from "$lib/components/items/model/resources";
  import { isBricked, type ItemNode, type Tree } from "$lib/components/items/model/tree";
  import { resourcePane, resourceRow } from "$lib/components/items/resourcesView";
  import type { LinkView } from "$lib/components/items/view";
  import { whereStore } from "$lib/components/items/where.svelte";
  import { oreName } from "$lib/ores";
  import { dataStore } from "$lib/state/data.svelte";
  import { itemsStore } from "$lib/state/items.svelte";
  import { layerStore } from "$lib/state/mapLayers.svelte";
  import { loadMiningAreas, loadMiningCatalog, miningStore, miningUi } from "$lib/state/mining.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";

  // The layout shows the page once they are read.
  const tree = $derived(itemsStore.tree as Tree);
  const places = $derived(whereStore.places!);

  const browse = ownedBrowse("", "best");
  const v = $derived(browse.values);
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  const BOXES = "boxes";
  const HAND = "hand";
  const min = $derived(Number(v.min) || 0);

  // ── What shows ────────────────────────────────────────────────────────────
  const owned = $derived(tree.items.filter((n) => n.item.resource && !isBricked(n)));
  const spots = $derived.by(() => {
    const some = new Set(owned.map((x) => places.of(x)?.spot));
    return places.spots.filter((s) => some.has(s));
  });
  // A place that holds nothing any more (an old link, a new reading) is none.
  const at = $derived(pickedPlace(spots, v.at));
  const scope = $derived(at ? v.at : "");
  const words = $derived(wordsOf(v.q));
  const textOf = (n: ItemNode) => ` ${n.item.resource!.name.toLowerCase()} ${searchText(n, places)} `;
  const found = $derived(words.length ? owned.filter((n) => words.every((w) => textOf(n).includes(w))) : owned);
  const inKind = (n: ItemNode) => !v.kind || isBulk(n) === (v.kind === BOXES);
  const here = $derived(found.filter((n) => isAt(scope, places.of(n))));
  const rated = $derived(materials(here, min));
  const shown = $derived(materials(here.filter(inKind), min));
  /** All there is of each, for the pane. */
  const whole = $derived(new Map(materials(owned).map((m) => [m.key, m])));

  const sort = $derived(RESOURCE_SORTS.some((s) => s.value === v.sort) ? v.sort : "best");
  const groups = $derived(groupMaterials(shown, sort).map((g) => ({ label: g.label, count: g.list.length, rows: g.list.map((m) => resourceRow(m, places)) })));
  const keyOf = (id: string) => {
    const n = tree.byId.get(id);
    return n?.type === "item" && n.item.resource ? materialKey(n) : "";
  };
  const selected = $derived((v.sel && shown.find((m) => m.key === keyOf(v.sel))?.nodes[0].id) || "");

  // ── The kinds and the head ────────────────────────────────────────────────
  const n = (list: Material[], bulk: boolean) => list.filter((m) => m.bulk === bulk).length;
  const kinds = $derived([
    {
      name: "",
      kinds: [
        { id: "", name: "All materials", icon: Layers, hue: "var(--muted-foreground)", n: rated.length },
        { id: BOXES, name: "In boxes", icon: Box, hue: "var(--hue-sand)", n: n(rated, true) },
        { id: HAND, name: "Picked by hand", icon: Hand, hue: "var(--hue-teal)", n: n(rated, false) },
      ],
    },
  ]);
  const steps = $derived(QUALITY_STEPS.map((q) => ({ q, n: materials(here.filter(inKind), q).length })));
  const TITLE: Record<string, string> = { [BOXES]: "In boxes", [HAND]: "Picked by hand" };
  const figures = $derived([
    { value: fmtN(shown.length), label: shown.length === 1 ? "material" : "materials" },
    ...(v.kind !== HAND ? [{ value: scu(shown.filter((m) => m.bulk).reduce((s, m) => s + m.total, 0)), label: "SCU in boxes" }] : []),
    ...(v.kind !== BOXES ? [{ value: fmtN(shown.filter((m) => !m.bulk).reduce((s, m) => s + m.total, 0)), label: "pieces" }] : []),
  ]);

  // ── The places ────────────────────────────────────────────────────────────
  const counts = $derived.by(() => {
    const list = found.filter((x) => inKind(x) && x.item.resource!.quality >= min);
    const count = (l: ItemNode[]) => new Set(l.map(materialKey)).size;
    const out = new Map([["", count(list)]]);
    for (const key of ["spot", "area"] as const) for (const [id, l] of grouped(list, (x) => places.of(x)?.[key].id)) if (id) out.set(id, count(l));
    return out;
  });
  const empty = $derived.by(() => {
    const what = v.q.trim() ? `No material called “${v.q.trim()}”` : min ? `No material of quality ${min} or more` : "No materials";
    const text = at ? `${what} ${atText(at)}` : what;
    return min || v.kind ? { text, label: "Any kind and quality", press: () => show({ min: "", kind: "" }) } : at ? { text, label: "Look everywhere", press: () => show({ at: "" }) } : { text, label: "Show everything", press: () => show({ q: "" }) };
  });

  // ── Where the pane leads ──────────────────────────────────────────────────
  const on = (module: string) => settingsStore.current?.enabled_modules.includes(module) ?? false;
  onMount(() => {
    const c = dataStore.channel;
    if (c && on("mining")) void Promise.all([loadMiningCatalog(c), loadMiningAreas(c)]);
  });
  function linksOf(m: Material): LinkView[] {
    const name = oreName(m.name);
    const links: LinkView[] = [];
    if (on("crafting")) links.push({ label: "Recipes that use it", href: `/crafting?${new URLSearchParams({ material: name })}` });
    if (on("mining")) {
      const label = "Where to mine it";
      const ore = layerStore.ores.find((o) => o.name === name);
      links.push(
        ore
          ? {
              label,
              press: () => {
                Object.assign(miningUi, { mode: "ore", ore: ore.id });
                void goto("/mining/rocks");
              },
            }
          : { label, off: miningStore.catalog && miningStore.areas ? "No rock has it" : "The rocks are not read yet" },
      );
    }
    return links;
  }
  const paneOf = (key: string) => {
    const m = whole.get(keyOf(key));
    return m ? resourcePane(m, places, { at: (id) => browse.set("at", id) }, linksOf(m)) : null;
  };
</script>

{#snippet rail(close: () => void)}
  {@const pick = (patch: Patch) => {
    close();
    show(patch);
  }}
  <OwnedKinds groups={kinds} picked={v.kind} onpick={(kind) => pick({ kind })} />
  <p class="label">Quality at least</p>
  {#each steps as s (s.q)}
    <RailEntry icon={Star} hue={s.q >= GOOD_QUALITY ? "var(--success)" : "var(--muted-foreground)"} name={s.q ? String(s.q) : "Any"} n={s.n} on={s.q === min} onclick={() => pick({ min: s.q ? String(s.q) : "" })} />
  {/each}
{/snippet}

<OwnedPage
  {browse}
  title={TITLE[v.kind] ?? "Resources"}
  icon={Gem}
  hue="var(--primary)"
  {figures}
  placeholder="Material or place"
  noun="Materials"
  railLabel="Kinds and qualities"
  kinds={rail}
  {spots}
  sky={whereStore.sky}
  count={(at) => counts.get(at) ?? 0}
  offers={[]}
  shown={plural(shown.length, "material")}
  sorts={RESOURCE_SORTS}
  {groups}
  {selected}
  {paneOf}
  {empty}
/>

<style>
  .label {
    margin: 0;
    padding: 14px 10px 4px;
  }
</style>
