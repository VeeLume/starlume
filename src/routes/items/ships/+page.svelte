<script lang="ts">
  // Your ships: where each one is and what you changed on it, those that are
  // not as their saved loadout first.
  //
  // Links from outside: `?sel=` names a ship by its tree id, `?q=` a search.
  import { onMount, untrack } from "svelte";
  import { goto } from "$app/navigation";
  import { Rocket } from "lucide-svelte";
  import { shipLook } from "$lib/catalog/look";
  import { fmtN, plural, wordsOf } from "$lib/catalog/model";
  import OwnedKinds from "$lib/components/items/OwnedKinds.svelte";
  import OwnedPage from "$lib/components/items/OwnedPage.svelte";
  import { ownedBrowse } from "$lib/components/items/browse";
  import { AWAY, UNSPAWNED, atText, pickedPlace } from "$lib/components/items/model/places";
  import { MY_SHIP_KINDS, OWNED_SHIP_SORTS, groupOwnedShips, shipCount, shipsOf, type OwnedShip } from "$lib/components/items/model/ships";
  import type { ShipNode, Tree } from "$lib/components/items/model/tree";
  import { shipPane, shipRow, type ShipWays } from "$lib/components/items/shipsView";
  import { whereStore } from "$lib/components/items/where.svelte";
  import { whenAsked } from "$lib/search/open.svelte";
  import { dataStore } from "$lib/state/data.svelte";
  import { itemsStore } from "$lib/state/items.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { loadShips, openCopy, shipsStore } from "$lib/state/ships.svelte";

  // The layout shows the page once they are read.
  const tree = $derived(itemsStore.tree as Tree);
  const places = $derived(whereStore.places!);

  const browse = ownedBrowse("", "place");
  const v = $derived(browse.values);
  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  // A ship's kind comes from its role, which the Ships catalog knows.
  onMount(() => {
    if (dataStore.channel && !shipsStore.ships) void loadShips(dataStore.channel);
  });
  const catalog = $derived(shipsStore.ships ?? (shipsStore.shipsError ? [] : null));

  // ── What shows ────────────────────────────────────────────────────────────
  const ships = $derived(catalog ? shipsOf(tree, places, catalog, v.show === "bricked") : []);
  const spots = $derived([...places.spots, AWAY, UNSPAWNED].filter((p) => ships.some((s) => s.spot === p)));
  // A place that holds nothing any more (an old link, a new reading) is none.
  const at = $derived(pickedPlace(spots, v.at));
  const scope = $derived(at ? v.at : "");
  const words = $derived(wordsOf(v.q));
  const found = $derived(words.length ? ships.filter((s) => words.every((w) => ` ${s.text} `.includes(w))) : ships);
  const isHere = (s: OwnedShip, at: string) => !at || s.spot?.id === at || s.area?.id === at;
  const here = $derived(found.filter((s) => isHere(s, scope)));
  const shown = $derived(v.kind ? here.filter((s) => s.kind === v.kind) : here);

  const sort = $derived(OWNED_SHIP_SORTS.some((s) => s.value === v.sort) ? v.sort : "place");
  const groups = $derived(groupOwnedShips(shown, sort).map((g) => ({ label: g.label, count: shipCount(g.ships), rows: g.ships.map(shipRow) })));
  const byId = $derived(new Map(ships.flatMap((s) => s.nodes.map((n) => [n.id, s] as const))));
  const named = $derived(byId.get(v.sel));
  const selected = $derived(named && shown.includes(named) ? named.node.id : "");

  // ── The kinds and the head ────────────────────────────────────────────────
  const kinds = $derived([
    { name: "", kinds: [{ id: "", name: "All ships", icon: Rocket, hue: "var(--muted-foreground)", n: shipCount(here) }] },
    { name: "Kinds", kinds: MY_SHIP_KINDS.map((k) => ({ id: k, name: k, ...shipLook(k), n: shipCount(here.filter((s) => s.kind === k)), never: !ships.some((s) => s.kind === k) })) },
  ]);
  const look = $derived(v.kind ? shipLook(v.kind) : { icon: Rocket, hue: "var(--primary)" });
  const figures = $derived([
    { value: fmtN(shipCount(shown)), label: shipCount(shown) === 1 ? "ship" : "ships" },
    ...(scope ? [] : [{ value: fmtN(shipCount(shown.filter((s) => s.area))), label: "with a known place" }]),
    { value: fmtN(shipCount(shown.filter((s) => s.changed))), label: "with parts you changed" },
  ]);

  // ── The places ────────────────────────────────────────────────────────────
  const count = (at: string) => shipCount(found.filter((s) => isHere(s, at) && (!v.kind || s.kind === v.kind)));

  const offers = $derived([
    {
      title: "Kinds",
      rows: !v.q ? [] : MY_SHIP_KINDS.map((k) => ({ key: k, label: k, n: shipCount(ships.filter((s) => s.kind === k && isHere(s, scope))), icon: shipLook(k).icon as unknown, pick: () => show({ q: "", kind: k }) })).filter((r) => r.n),
    },
  ]);
  const empty = $derived.by(() => {
    const what = v.q.trim() ? `No ship with “${v.q.trim()}”` : `No ${(v.kind || "ships").toLowerCase()}`;
    const text = at ? `${what} ${atText(at)}` : what;
    return v.kind ? { text, label: "Look in all ships", press: () => show({ kind: "" }) } : at ? { text, label: "Look everywhere", press: () => show({ at: "" }) } : { text, label: "Show every ship", press: () => show({ q: "" }) };
  });
  const filters = $derived([
    {
      id: "show",
      label: "Show",
      wide: true,
      value: v.show,
      options: [
        { value: "", label: "Every ship" },
        { value: "bricked", label: "Bricked ones too" },
      ],
    },
  ]);

  // ── Where the pane leads ──────────────────────────────────────────────────
  // "Open in Ships": the same ship there, on this copy's saved loadout. Only a
  // copy with an entitlement has one (a bricked one has none).
  const shipsOn = $derived(settingsStore.current?.enabled_modules.includes("ships") ?? false);
  const roles = $derived(new Map((catalog ?? []).map((s) => [s.guid.toLowerCase(), s.role])));
  function inShips({ ship }: ShipNode) {
    if (!shipsOn) return null;
    const label = "Open in Ships";
    const guid = ship.kind.guid.toLowerCase();
    if (!ship.key.startsWith("urn:") || !roles.has(guid)) return { label, off: "Not a ship the Ships page lists" };
    return {
      label,
      press: () => {
        if (!dataStore.channel) return;
        void openCopy(dataStore.channel, guid, ship.key);
        void goto("/ships/build");
      },
    };
  }
  /** Show a ship wherever it stands: what hides it is taken away. */
  function open(id: string) {
    if (tree.byId.has(id) || byId.has(id)) browse.setMany({ q: "", at: "", kind: "", sel: id });
  }
  const paneOf = (key: string) => {
    const s = byId.get(key);
    if (!s) return null;
    const ways: ShipWays = {
      places,
      tree,
      roleOf: (n) => roles.get(n.ship.kind.guid.toLowerCase()) ?? null,
      pick: open,
      item: (id) => void goto(`/items?${new URLSearchParams({ sel: id })}`),
      build: inShips(s.node),
    };
    return shipPane(s, ways);
  };
  const openLinked = () => {
    if (v.sel && catalog && !selected) open(v.sel);
  };
  // Once the catalog is there: without it there is no list yet.
  let opened = false;
  $effect(() => {
    if (!catalog || opened) return;
    opened = true;
    untrack(openLinked);
  });
  whenAsked(openLinked);
</script>

{#snippet rail(close: () => void)}
  <OwnedKinds
    groups={kinds}
    picked={v.kind}
    onpick={(kind) => {
      close();
      show({ kind });
    }}
  />
{/snippet}

{#if catalog}
  <OwnedPage
    {browse}
    title={v.kind || "Ships"}
    {...look}
    {figures}
    placeholder="Ship, part or place"
    noun="Ships"
    railLabel="Kinds"
    kinds={rail}
    {spots}
    sky={whereStore.sky}
    {count}
    {filters}
    {offers}
    shown={plural(shipCount(shown), "ship")}
    sorts={OWNED_SHIP_SORTS}
    {groups}
    {selected}
    {paneOf}
    {empty}
    onfilter={(_, value) => show({ show: value })}
  />
{/if}
