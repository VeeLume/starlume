<script lang="ts" module>
  import {
    Crosshair,
    Fan,
    Fuel,
    HeartPulse,
    Radar,
    Rocket,
    Shield,
    ShieldAlert,
    Sparkles,
    Target,
    Zap,
  } from "lucide-svelte";
  import type { SystemView } from "$lib/bindings";

  export type Sys = { id: SystemView; label: string; hue: string; icon: typeof Zap };
  export const SYSTEMS: Sys[] = [
    { id: "weapons", label: "Weapons", hue: "var(--hue-apricot)", icon: Crosshair },
    { id: "turrets", label: "Turrets", hue: "var(--hue-rose)", icon: Target },
    { id: "missiles", label: "Missiles", hue: "var(--hue-sand)", icon: Rocket },
    { id: "countermeasures", label: "Countermeasures", hue: "var(--hue-sand)", icon: Sparkles },
    { id: "shields", label: "Shields", hue: "var(--hue-sky)", icon: Shield },
    { id: "powerPlants", label: "Power plants", hue: "var(--primary)", icon: Zap },
    { id: "coolers", label: "Coolers", hue: "var(--hue-teal)", icon: Fan },
    { id: "quantum", label: "Quantum", hue: "var(--primary)", icon: Sparkles },
    { id: "radar", label: "Radar", hue: "var(--hue-sky)", icon: Radar },
    { id: "lifeSupport", label: "Life support", hue: "var(--hue-teal)", icon: HeartPulse },
    { id: "fuel", label: "Fuel", hue: "var(--hue-sand)", icon: Fuel },
    { id: "docked", label: "Docked", hue: "var(--hue-sky)", icon: ShieldAlert },
  ];
  /** A column's entry: one system's panel, or one panel over several
   *  (the pilot's guns and the turrets share the weapons pool; only who
   *  aims them differs), led by the first. */
  export type Entry = SystemView | SystemView[];
  /** A group's name inside a shared panel: who controls it. */
  const GROUP: Partial<Record<SystemView, string>> = { weapons: "Pilot", turrets: "Turrets" };
  /** One figure of a system's header line: value and its unit. */
  export type Fig = { v: string; u: string; warn?: boolean; change?: Change | null };
  /** A figure's change against stock: the signed text and whether it is
   *  for the better. */
  export type Change = { text: string; good: boolean };
  /** `now` against `before` as a change, none when equal or unknown. */
  export function change(now: number | null, before: number | null | undefined, better = 1, digits = 0): Change | null {
    if (now === null || before === null || before === undefined) return null;
    const d = now - before;
    if (Math.abs(d) < 0.5 * 10 ** -digits) return null;
    const mag = Math.abs(d).toLocaleString("en-US", { maximumFractionDigits: digits });
    return { text: `${d > 0 ? "+" : "−"}${mag}`, good: d * better > 0 };
  }
  /** Offense; defence and power; travel and utility. */
  export const GRID_COLUMNS: SystemView[][] = [
    ["weapons", "turrets", "missiles", "countermeasures"],
    ["shields", "powerPlants", "coolers"],
    ["quantum", "radar", "lifeSupport", "fuel", "docked"],
  ];
</script>

<script lang="ts">
  // The loadout as system panels in fixed columns (by default three:
  // offense; defence and power; travel and utility), so opening one panel
  // never moves the others. A panel leads with its system's figure (the guns' DPS, the
  // shields' HP, the coolers' coolant); its rows are the parts, one line
  // each: size, name, grade, the part's lead figure, power, and its key
  // figures under the name (./figures, shared with the picker). Every part
  // is its own line; mounts fold: a turret reads "4× CF-337" until it opens
  // on its guns, a rack "16× StrikeForce II", and the pilot's guns of one
  // kind "4× CF-557".
  // A locked part's size badge is dimmed; a part on the power network has
  // a power button (the power panel's icon does the same). A part tried as
  // crafted (the picker's "Crafted") says its quality and the figures its
  // recipe changes, under its own. Beside a loadout it is compared with, a
  // part that differs says what was there and is tinted. Its two ratings are
  // among the parts of its type and size (./model/partRating).
  import { ChevronDown, ChevronRight, Power } from "lucide-svelte";
  import type { ColumnView, GainView, GunView, SlotView } from "$lib/bindings";
  import { damageType, lineFigures } from "./figures";
  import { byPort } from "./model/changes";
  import { ratingHeads, type PartRating, type RatePart } from "./model/partRating";

  let {
    slots,
    off,
    powered,
    guns,
    selected = null,
    onpick,
    ontoggle,
    onhover,
    weaponPool = null,
    columns = GRID_COLUMNS,
    lines = null,
    stock = null,
    rate,
  }: {
    slots: SlotView[];
    /** Port paths (`/`-joined) switched off. */
    off: string[];
    /** Port paths on the power network. */
    powered: Set<string>;
    /** Each gun's damage under the current power, by port path. */
    guns: Map<string, GunView>;
    selected?: string | null;
    /** Open the picker on these ports (a folded line's every part). */
    onpick: (slots: SlotView[]) => void;
    ontoggle: (paths: string[]) => void;
    /** The box under the pointer, the ports of its line or its parts, and
     *  whether it is one line. */
    onhover: (system: SystemView | null, ports: string[] | null, line: boolean) => void;
    /** The power panel's weapons pool: what it gives the guns. */
    weaponPool?: ColumnView | null;
    /** The panels each column shows, top to bottom. */
    columns?: Entry[][];
    /** The ship-level figures a system's header line adds (missiles,
     *  shields, quantum). Given, every panel carries its own figures in a
     *  line under its header, the guns' power share among them; absent,
     *  the guns' power is the bar it was. */
    lines?: Partial<Record<SystemView, Fig[]>> | null;
    /** The same ship with the loadout it is compared with (same power):
     *  headers and parts show their change against it. Null: the same. */
    stock?: { slots: SlotView[]; guns: Map<string, GunView> } | null;
    /** A part's ratings among its type and size. */
    rate: RatePart;
  } = $props();

  const sysOf = (id: SystemView) => SYSTEMS.find((s) => s.id === id)!;
  const COLUMNS = $derived(
    columns.map((col) =>
      col.map((e) => {
        const members = (Array.isArray(e) ? e : [e]).map(sysOf);
        return { sys: members[0], members };
      }),
    ),
  );

  const key = (s: SlotView) => s.path.join("/");
  /** The part line under the pointer, else the whole box, for the holo. */
  let hoveredPorts = "";
  function hovering(e: MouseEvent | null, system: SystemView | null, cards: SlotView[]) {
    const line = (e?.target as HTMLElement | undefined)?.closest<HTMLElement>("[data-ports]");
    const ports = system === null ? null : line ? line.dataset.ports!.split("|") : cards.map(key);
    const now = `${system}:${ports?.join("|")}`;
    if (now === hoveredPorts) return;
    hoveredPorts = now;
    onhover(system, ports, !!line);
  }
  const num = (v: number, d = 0) => v.toLocaleString("en-US", { maximumFractionDigits: d });
  const stat = (s: SlotView, k: string) => s.stats.find((x) => x.key === k)?.value ?? null;

  /** A mount holds the parts a row lists (gimbal, turret, rack, dock). */
  const mount = (s: SlotView) =>
    s.itemType === "Turret" || s.itemType === "TurretBase" || s.itemType === "MissileLauncher" || s.itemType === "DockingCollar";

  /** The parts below a mount, depth first, mounts skipped. */
  function leaves(s: SlotView): SlotView[] {
    return s.children.flatMap((c) => (mount(c) ? leaves(c) : c.system === "other" ? [] : [c]));
  }

  const isOff = (s: SlotView) => off.some((o) => key(s) === o || key(s).startsWith(o + "/"));
  const gunDps = (ss: SlotView[], g = guns) => ss.reduce((n, s) => n + (g.get(key(s))?.sustained ?? 0), 0);
  const gunBurst = (ss: SlotView[], g = guns) => ss.reduce((n, s) => n + (g.get(key(s))?.burst ?? 0), 0);

  /** A panel's header figure as a number, for its change against stock
   *  (the text is `summary`'s). */
  function headNum(sys: SystemView, cards: SlotView[], g: Map<string, GunView>): number | null {
    const parts = cards.flatMap((c) => (mount(c) ? leaves(c) : [c]));
    const sum = (k: string, ss = parts) => ss.reduce((n, s) => n + (stat(s, k) ?? 0), 0);
    switch (sys) {
      case "weapons":
      case "turrets":
        return gunDps(parts, g);
      case "missiles":
        return parts.filter((p) => p.itemType === "Missile").length;
      case "shields":
        return sum("hp");
      case "powerPlants":
        return sum("output");
      case "coolers":
        return sum("coolant");
      case "fuel":
        return sum("capacity", parts.filter((p) => p.itemType === "FuelTank"));
      default:
        return null;
    }
  }
  /** The stock ship's cards of these systems. */
  const stockCards = (ids: SystemView[]) => (stock ? stock.slots.filter((c) => ids.includes(c.system)) : []);
  function headChange(sys: SystemView, ids: SystemView[], cards: SlotView[]): Change | null {
    if (!stock) return null;
    const digits = sys === "coolers" ? 1 : 0;
    return change(headNum(sys, cards, guns), headNum(sys, stockCards(ids), stock.guns), 1, digits);
  }

  /** What was on a port in the loadout compared with. */
  const before = $derived(stock ? byPort(stock.slots) : null);
  /** The part that was there when it differs, "" for an empty port. */
  function wasOn(ss: SlotView[]): string | null {
    if (!before) return null;
    const moved = ss.filter((s) => before.get(key(s))?.item !== s.item);
    return moved.length ? (before.get(key(moved[0]))?.name ?? "") : null;
  }
  /** The change of these parts' figure against it. */
  function figChange(ss: SlotView[]): Change | null {
    if (!before || !stock || wasOn(ss) === null) return null;
    const old = ss.map((s) => before.get(key(s))).filter((s): s is SlotView => !!s);
    if (ss[0].itemType === "WeaponGun") return change(gunDps(ss), gunDps(old, stock.guns));
    const k = LEAD[ss[0].itemType ?? ""];
    return k && old[0]?.itemType === ss[0].itemType ? change(stat(ss[0], k), stat(old[0], k), 1, 0) : null;
  }
  const ratings = (s: SlotView | undefined) => (s?.item ? rate(s.itemType, s.size, s.stats) : []);
  /** The heads over a panel's ratings. */
  const heads = (cards: SlotView[]) => ratingHeads(cards.flatMap((c) => (mount(c) ? leaves(c) : [c])).find((p) => p.item)?.itemType);

  /** The stat a part's lead figure is (a gun leads with its DPS, no stat). */
  const LEAD: Record<string, string> = {
    PowerPlant: "output",
    Cooler: "coolant",
    Shield: "hp",
    QuantumDrive: "qspeed",
    Radar: "aim",
    WeaponDefensive: "ammo",
    FuelTank: "capacity",
    QuantumFuelTank: "capacity",
  };
  /** A part's line. A gun's fire time is the one under its power now (an
   *  energy gun loads fewer shots on fewer pips), not the item's own. */
  const facts = (s: SlotView) => {
    const fs = lineFigures(s.itemType ?? "", s.stats, LEAD[s.itemType ?? ""] ?? null);
    const g = s.itemType === "WeaponGun" ? guns.get(key(s)) : undefined;
    if (!g || g.fires === null) return fs;
    return fs.map((f) => (f.label === "fires" ? { ...f, text: `${num(g.fires!, 1)} s` } : f));
  };

  /** The figure a part leads with, by what it is. */
  function figure(s: SlotView): string {
    switch (s.itemType) {
      case "WeaponGun":
        return guns.has(key(s)) ? num(gunDps([s])) : "";
      case "PowerPlant":
        return stat(s, "output") !== null ? num(stat(s, "output")!) : "";
      case "Cooler":
        return stat(s, "coolant") !== null ? num(stat(s, "coolant")!, 1) : "";
      case "Shield":
        return stat(s, "hp") !== null ? num(stat(s, "hp")!) : "";
      case "QuantumDrive":
        return stat(s, "qspeed") !== null ? `${num(stat(s, "qspeed")! / 1000)} Mm/s` : "";
      case "Radar":
        return stat(s, "aim") !== null ? `${num(stat(s, "aim")!)} m` : "";
      case "WeaponDefensive":
        return stat(s, "ammo") !== null ? num(stat(s, "ammo")!) : "";
      case "FuelTank":
      case "QuantumFuelTank":
        return stat(s, "capacity") !== null ? `${num(stat(s, "capacity")!, 1)} SCU` : "";
      default:
        return "";
    }
  }


  /** A crafted figure: its value as crafted (a percent-only one has none)
   *  and the change, signed. */
  const gainValue = (g: GainView) => (g.value === null ? "" : `${num(g.value, Math.abs(g.value) < 100 ? 2 : 0)}${g.unit}`);
  const gainPct = (g: GainView) => `${g.pct > 0 ? "+" : "−"}${num(Math.abs(g.pct), 1)} %`;

  /** Class and grade as the game says them ("Civilian C"). */
  const tier = (s: SlotView) =>
    s.itemType === "WeaponGun" || s.itemType === "Missile" ? "" : [s.class, s.grade >= 1 && s.grade <= 4 ? "ABCD"[s.grade - 1] : ""].filter(Boolean).join(" ");

  /** A countermeasure launcher's kind, from its name (`Joker Defcon - Noise
   *  Launcher` → `Noise`). */
  const cmKind = (s: SlotView) => (s.name ?? "").split(" - ").at(-1)?.replace(/ Launcher$/, "") ?? "";

  /** What a panel's header leads with. */
  function summary(sys: SystemView, cards: SlotView[]): { fig: string; sub: string } {
    const parts = cards.flatMap((c) => (mount(c) ? leaves(c) : [c]));
    const sizes = (ss: SlotView[]) => {
      const by = new Map<number, number>();
      for (const s of ss) if (s.size) by.set(s.size, (by.get(s.size) ?? 0) + 1);
      return [...by.entries()].sort((a, b) => b[0] - a[0]).map(([size, n]) => `${n} × S${size}`).join(" + ");
    };
    const sum = (k: string) => parts.reduce((n, s) => n + (stat(s, k) ?? 0), 0);
    switch (sys) {
      case "weapons":
      case "turrets":
        return { fig: `${num(gunDps(parts))} dps`, sub: sizes(parts.filter((p) => p.itemType === "WeaponGun")) };
      case "missiles":
        return { fig: `${parts.filter((p) => p.itemType === "Missile").length}`, sub: sizes(parts) };
      case "countermeasures":
        return { fig: parts.map((p) => num(stat(p, "ammo") ?? 0)).join(" / "), sub: parts.map(cmKind).join(" / ").toLowerCase() };
      case "shields":
        return { fig: `${num(sum("hp"))} HP`, sub: sizes(parts) };
      case "powerPlants":
        return { fig: `${num(sum("output"))} pips`, sub: sizes(parts) };
      case "coolers":
        return { fig: `${num(sum("coolant"), 1)} coolant`, sub: sizes(parts) };
      case "fuel": {
        const h = parts.filter((p) => p.itemType === "FuelTank").reduce((n, p) => n + (stat(p, "capacity") ?? 0), 0);
        const q = parts.filter((p) => p.itemType === "QuantumFuelTank").reduce((n, p) => n + (stat(p, "capacity") ?? 0), 0);
        return { fig: `${num(h, 1)} SCU`, sub: q ? `hydrogen, ${num(q, 1)} SCU quantum` : "hydrogen" };
      }
      default:
        return { fig: "", sub: sizes(parts) };
    }
  }

  /** Rows of a panel: a mount is one row over its parts (folded while
   *  they are all alike); fuel intakes, which hold nothing, are left out.
   *  The pilot's guns of one kind fold the same way, into one row where
   *  the first of them sits (`fold`), "4× CF-557" until opened. */
  type Row = { head: SlotView; parts: SlotView[]; mount: boolean; fold?: boolean };
  function rows(cards: SlotView[]): Row[] {
    const base: Row[] = cards
      .filter((c) => c.itemType !== "FuelIntake")
      .map((c) => (mount(c) ? { head: c, parts: leaves(c), mount: true } : { head: c, parts: [c], mount: false }));
    const gun = (r: Row) => (!r.mount || gimbal(r)) && r.parts.length === 1 && r.parts[0].itemType === "WeaponGun" && !!r.parts[0].item;
    const kind = new Map<string, SlotView[]>();
    for (const r of base) if (gun(r)) kind.set(r.parts[0].item!, [...(kind.get(r.parts[0].item!) ?? []), r.parts[0]]);
    return base.flatMap((r): Row[] => {
      if (!gun(r)) return [r];
      const same = kind.get(r.parts[0].item!)!;
      if (same.length === 1) return [r];
      return same[0] === r.parts[0] ? [{ head: r.head, parts: same, mount: true, fold: true }] : [];
    });
  }
  let open = $state<Record<string, boolean>>({});
  const alike = (ps: SlotView[]) => ps.length > 1 && ps.every((p) => p.item === ps[0].item);

  /** What the guns on the weapons pool ask for against what the pool
   *  gives them now: below 100 % every gun's sustained damage is capped. */
  const gunPower = $derived.by(() => {
    if (!weaponPool) return null;
    const members = new Set(weaponPool.items);
    const all = (ss: SlotView[]): SlotView[] => ss.flatMap((s) => [s, ...all(s.children)]);
    const need = all(slots)
      .filter((s) => members.has(key(s)) && s.itemType === "WeaponGun" && !isOff(s))
      .reduce((n, s) => n + (stat(s, "power") ?? 0), 0);
    if (need <= 0) return null;
    const given = weaponPool.off || weaponPool.excluded ? 0 : weaponPool.level;
    return { need, given, share: Math.min(given / need, 1) };
  });

  const gunsIn = (cards: SlotView[]) => cards.flatMap((c) => (mount(c) ? leaves(c) : [c])).filter((p) => p.itemType === "WeaponGun");

  /** A panel's header line: what its header figure leaves out. */
  function line(sys: SystemView, cards: SlotView[], members: SystemView[]): Fig[] {
    const out: Fig[] = [];
    if (sys === "weapons" || sys === "turrets") {
      const parts = gunsIn(cards);
      const burst = gunBurst(parts);
      const before = stock ? gunBurst(gunsIn(stockCards(members)), stock.guns) : null;
      if (burst > 0) out.push({ v: num(burst), u: "burst", change: change(burst, before) });
      // spviewer's figure: a 30 s engagement from cold, full guns.
      const windowed = (ss: SlotView[], g: Map<string, GunView>) => ss.reduce((n, s) => n + (g.get(key(s))?.window ?? 0), 0);
      const win = windowed(parts, guns);
      if (win > 0)
        out.push({
          v: num(win),
          u: "over 30 s",
          change: change(win, stock ? windowed(gunsIn(stockCards(members)), stock.guns) : null),
        });
      if (members.length === 1 && sys === "turrets") out.push({ v: `${parts.length}`, u: "guns" });
      if (gunPower && members.includes(poolBox))
        out.push({ v: `${num(gunPower.given, 1)} of ${num(gunPower.need, 1)}`, u: `pips, ${Math.round(gunPower.share * 100)} %`, warn: gunPower.share < 1 });
    } else if (sys === "fuel") {
      const sub = summary(sys, cards).sub;
      if (sub) out.push({ v: "", u: sub });
    }
    return [...out, ...(lines?.[sys] ?? [])];
  }

  const bySystem = $derived(new Map(SYSTEMS.map((s) => [s.id, slots.filter((c) => c.system === s.id)])));
  /** The box that carries the weapons pool's share: the pilot's guns, or
   *  the turrets on a ship without. */
  const poolBox = $derived(bySystem.get("weapons")?.length ? "weapons" : "turrets");

  /** A part's name for its place: a gun in a gimbal goes by the gimbal's
   *  port ("Weapon - Top Left", "Turret Weapon Slot 1"), not its own
   *  ("Slot"). */
  /** Siblings sometimes share a label in the game data (the Mk V's
   *  `hardpoint_gun_s5_body_left` and `_body_right` both read "Weapon -
   *  Bottom Left"); the port name is the real key, so a shared label gets
   *  the port's own words after it (", body right"). */
  const portHint = (s: SlotView) =>
    (s.path.at(-1) ?? "")
      .replace(/^hardpoint_/, "")
      .replace(/^(gun|weapon|turret)_/, "")
      .replace(/^s\d+_/, "")
      .replaceAll("_", " ");
  const labels = $derived.by(() => {
    const out = new Map<string, string>();
    const walk = (ss: SlotView[], above: string | null) => {
      const seen = new Map<string, number>();
      for (const s of ss) if (s.label && s.label !== "Slot") seen.set(s.label, (seen.get(s.label) ?? 0) + 1);
      for (const s of ss) {
        const shared = !!s.label && (seen.get(s.label) ?? 0) > 1;
        const own = s.label && s.label !== "Slot" ? (shared ? `${s.label}, ${portHint(s)}` : s.label) : above;
        if (own) out.set(key(s), own);
        walk(s.children, mount(s) ? own : null);
      }
    };
    walk(slots, null);
    return out;
  });
  /** A gimbal holding one gun is that gun's row, not a fold. */
  const gimbal = (r: Row) => r.mount && r.head.subType === "GunTurret" && r.parts.length === 1;
</script>

{#snippet lead(s: SlotView | null)}
  <span class="sz" class:locked={s && !s.editable} data-tip={s && !s.editable ? "Can't be changed" : undefined}>{s?.size ? `S${s.size}` : ""}</span>
{/snippet}

{#snippet title(name: string)}<b data-tip={name}>{name}</b>{/snippet}

{#snippet figuresOf(s: SlotView)}
  {#if s.itemType === "WeaponGun" && damageType(s.stats)}<span>{damageType(s.stats)}</span>{/if}
  {#each facts(s) as f (f.label + f.text)}<span>{f.label} {f.text}</span>{/each}
{/snippet}

{#snippet rated(list: PartRating[])}
  <span class="rated">
    {#each list as r (r.key)}<span class="rt" style:--on="{r.strength * 100}%" data-tip={r.tip}>{r.points ?? "–"}</span>{/each}
  </span>
{/snippet}

{#snippet changed(ss: SlotView[])}
  {@const ch = figChange(ss)}
  {#if ch}<small class="chg" class:good={ch.good} class:bad={!ch.good}>{ch.text}</small>{/if}
{/snippet}

{#snippet wasHere(ss: SlotView[])}
  {@const was = wasOn(ss)}
  {#if was !== null}<span class="was">{was ? `was ${was}` : "was empty"}</span>{/if}
{/snippet}

{#snippet power(on: boolean, paths: string[], label: string)}
  <button type="button" class="pw" class:offb={!on} data-tip={on ? "Switch off" : "Switch on"} aria-label="{on ? 'Switch off' : 'Switch on'} {label}" onclick={() => ontoggle(paths)}
    ><Power size={13} /></button
  >
{/snippet}

{#snippet gains(gs: GainView[])}
  <span class="facts">
    {#each gs as g (g.label)}<span
        >{g.label} {gainValue(g)}<small class="chg" class:good={g.improved === true} class:bad={g.improved === false}>{gainPct(g)}</small></span
      >{/each}
  </span>
{/snippet}

{#snippet part(s: SlotView, sub: boolean)}
  {@const k = key(s)}
  {@const offNow = isOff(s)}
  <div class="ln" class:sel={selected === k} class:off={offNow} class:sub class:new={wasOn([s]) !== null} data-ports={k}>
    <span class="chev"></span>
    {@render lead(s)}
    <button type="button" class="nm" disabled={!s.editable} data-part onclick={() => onpick([s])}>
      {@render title(s.itemType === "WeaponDefensive" ? `${cmKind(s)} launcher` : (s.name ?? "Empty"))}
      <span class="facts">
        {@render wasHere([s])}
        {#if s.crafted}<span class="crafted" data-tip="Tried as crafted, every material at this quality">crafted Q{s.crafted.quality}</span>{/if}
        {#if sub && labels.get(k)}<span>{labels.get(k)}</span>{/if}
        {#if tier(s)}<span>{tier(s)}</span>{/if}
        {@render figuresOf(s)}
      </span>
      {#if s.crafted?.gains.length}
        {@render gains(s.crafted.gains)}
      {/if}
    </button>
    {@render rated(ratings(s))}
    <span class="fig">{figure(s)}{@render changed([s])}</span>
    {#if powered.has(k)}{@render power(!offNow, [k], s.name ?? "")}{:else}<span></span>{/if}
  </div>
  {#each s.children.filter((c) => !mount(c) && c.system !== "other" && c.item) as c (key(c))}
    {@render part(c, true)}
  {/each}
{/snippet}

<div class="systems" style:--cols={COLUMNS.length}>
  {#each COLUMNS as col, ci (ci)}
    <div class="col">
      {#each col as { sys, members } (sys.id)}
        {@const cards = members.flatMap((m) => bySystem.get(m.id) ?? [])}
        {@const ids = members.map((m) => m.id)}
        {#if cards.length}
          {@const sum = summary(sys.id, cards)}
          {@const Icon = sys.icon}
          {@const hs = heads(cards)}
          <section
            class="sys"
            class:plain={!hs.length}
            class:flat={!members.some((m) => rows(bySystem.get(m.id) ?? []).some((r) => r.fold || (r.mount && !gimbal(r))))}
            style:--hue={sys.hue}
            onmousemove={(e) => hovering(e, sys.id, cards)}
            onmouseleave={() => hovering(null, null, [])}
            aria-label={sys.label}
          >
            <header>
              <Icon size={17} />
              <b>{sys.label}</b>
              <span class="sfig">{sum.fig}</span>
              {#if lines}
                {@const ch = headChange(sys.id, ids, cards)}
                {#if ch}<small class="chg" class:good={ch.good} class:bad={!ch.good}>{ch.text}</small>{/if}
              {/if}
            </header>
            {#if lines}
              {@const figs = line(sys.id, cards, ids)}
              {#if figs.length}
                <p class="sline">
                  {#each figs as f, i (i)}<span class:warn={f.warn}
                      >{#if f.v}<b>{f.v}</b>{/if}{f.u}{#if f.change}<small class="chg" class:good={f.change.good} class:bad={!f.change.good}
                          >{f.change.text}</small
                        >{/if}</span
                    >{/each}
                </p>
              {/if}
            {:else if gunPower && sys.id === poolBox}
              {@const g = gunPower}
              <div class="need" data-tip="The weapons pool feeds every gun, pilot and turret alike">
                <span>Power</span>
                <span class="tr"><i class:short={g.share < 1} style:width="{g.share * 100}%"></i></span>
                <b>{num(g.given, 1)} of {num(g.need, 1)} pips</b>
                <small class:short={g.share < 1}>{Math.round(g.share * 100)} %</small>
              </div>
            {/if}
            {#if hs.length}<div class="heads">{#each hs as h (h)}<span>{h}</span>{/each}</div>{/if}
            {#if members.length > 1}
              {#each members as m (m.id)}
                {@const own = bySystem.get(m.id) ?? []}
                {#if own.length}
                  {@const gs = gunsIn(own)}
                  <div class="grp">
                    <b>{GROUP[m.id] ?? m.label}</b>
                    {#if gs.length}<span>{gs.length} guns</span>{/if}
                    <span class="fig">{gs.length ? `${num(gunDps(gs))} dps` : ""}</span>
                  </div>
                  {#each rows(own) as r (key(r.head))}{@render row(r)}{/each}
                {/if}
              {/each}
            {:else}
              {#each rows(cards) as r (key(r.head))}{@render row(r)}{/each}
            {/if}
          </section>
        {/if}
      {/each}
    </div>
  {/each}
</div>

{#snippet row(r: Row, sub = false)}
  {#if r.fold}
    {@const k = `fold:${key(r.head)}`}
    {@const fold = !open[k]}
    {@const lead0 = r.parts[0]}
    {@const offN = r.parts.filter(isOff).length}
    {@const paths = r.parts.filter((p) => powered.has(key(p))).map(key)}
    <div class="ln" class:off={offN === r.parts.length} class:sub class:new={wasOn(r.parts) !== null} data-ports={r.parts.map(key).join("|")}>
      <button type="button" class="chev" onclick={() => (open[k] = !open[k])} aria-expanded={!fold} aria-label={fold ? "Show each" : "Fold"}>
        {#if fold}<ChevronRight size={13} />{:else}<ChevronDown size={13} />{/if}
      </button>
      {@render lead(lead0)}
      <button type="button" class="nm" onclick={() => (open[k] = !open[k])}>
        {@render title(`${r.parts.length}× ${lead0.name}`)}
        <span class="facts">
          {@render wasHere(r.parts)}
          {#if r.parts.some((p) => p.crafted)}
            {@const n = r.parts.filter((p) => p.crafted).length}
            <span class="crafted">{n < r.parts.length ? `${n} crafted` : "crafted"}{alike(r.parts) && r.parts.every((p) => p.crafted?.quality === lead0.crafted?.quality) ? ` Q${lead0.crafted?.quality}` : ""}</span>
          {/if}
          {#if offN && offN < r.parts.length}<span>{offN} off</span>{/if}
          {@render figuresOf(lead0)}
        </span>
      </button>
      {@render rated(ratings(lead0))}
      <span class="fig">{num(gunDps(r.parts))}{@render changed(r.parts)}</span>
      {#if paths.length}{@render power(offN < r.parts.length, paths, lead0.name ?? "")}{:else}<span></span>{/if}
    </div>
    {#if !fold}
      {#each r.parts as p (key(p))}{@render part(p, true)}{/each}
      {#if r.parts.every((p) => p.editable)}
        <button type="button" class="all" data-part onclick={() => onpick(r.parts)}>Swap all {r.parts.length}</button>
      {/if}
    {/if}
  {:else if gimbal(r)}
    {@render part(r.parts[0], sub)}
  {:else if r.mount}
    {@const k = key(r.head)}
    {@const fold = !open[k]}
    {@const mOff = isOff(r.head)}
    {@const dps = gunDps(r.parts)}
    {@const one = !!r.parts[0]?.item && (r.parts.length === 1 || alike(r.parts))}
    <div class="ln" class:off={mOff} class:sub class:new={wasOn(r.parts) !== null} data-ports={k}>
      <button type="button" class="chev" onclick={() => (open[k] = !open[k])} aria-expanded={!fold} aria-label={fold ? "Show each" : "Fold"}>
        {#if fold}<ChevronRight size={13} />{:else}<ChevronDown size={13} />{/if}
      </button>
      {@render lead(r.parts[0] ?? null)}
      <button type="button" class="nm" onclick={() => (open[k] = !open[k])}>
        {@render title(one ? (r.parts.length > 1 ? `${r.parts.length}× ${r.parts[0].name}` : (r.parts[0].name ?? "Empty")) : (r.head.label ?? r.head.name ?? ""))}
        <span class="facts">
          {@render wasHere(r.parts)}
          {#if one}<span>{r.head.label ?? ""}</span>{@render figuresOf(r.parts[0])}{:else if r.parts.length}<span>{r.parts.length} mixed parts</span>{/if}
        </span>
      </button>
      {@render rated(one ? ratings(r.parts[0]) : [])}
      <span class="fig">{dps > 0 ? num(dps) : ""}{#if r.parts.length}{@render changed(r.parts)}{/if}</span>
      {#if powered.has(k) || r.parts.some((p) => powered.has(key(p)))}{@render power(!mOff, [k], r.head.label ?? r.head.name ?? "")}{:else}<span></span>{/if}
    </div>
    {#if !fold}
      {#if r.head.itemType === "MissileLauncher"}
        <div class="racks">
          {#each r.parts as p (key(p))}
            <button type="button" class="slotchip" class:sel={selected === key(p)} disabled={!p.editable} data-part onclick={() => onpick([p])} data-tip={p.label}>
              <small>{p.label?.replace(/^Missile Slot /, "") ?? ""}</small><b>{p.name}</b>
            </button>
          {/each}
        </div>
      {:else}
        {#each r.parts as p (key(p))}{@render part(p, true)}{/each}
      {/if}
      {#if r.parts.length > 1 && r.parts.every((p) => p.editable)}
        <button type="button" class="all" data-part onclick={() => onpick(r.parts)}>Swap all {r.parts.length}</button>
      {/if}
    {/if}
  {:else}
    {@render part(r.head, sub)}
  {/if}
{/snippet}

<style>
  .systems {
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    gap: 10px;
    align-items: start;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .sys {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    padding: 10px 14px;
    border-radius: 12px;
    background: color-mix(in oklab, var(--hue) 9%, var(--background));
  }
  /* One line: glyph, system, its figure. */
  header {
    display: flex;
    align-items: baseline;
    gap: 9px;
    padding-bottom: 4px;
    color: color-mix(in oklab, var(--hue) 62%, var(--foreground));
  }
  header > :global(svg) {
    flex: none;
    align-self: center;
  }
  header b {
    flex: 1;
    min-width: 0;
    font-family: var(--font-display);
    font-size: 1.125rem;
    font-weight: 700;
    line-height: 1.3;
  }
  .sfig {
    font-size: 1.125rem;
    font-weight: 700;
    color: var(--foreground);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  header .chg {
    order: 1;
  }
  /* The system's other figures, each on its own. */
  .sline {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 18px;
    margin: 0;
    padding-bottom: 4px;
    font-size: 0.8125rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .sline b {
    margin-right: 5px;
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  .sline .warn,
  .sline .warn b {
    color: var(--warning-text);
  }
  .chg {
    margin-left: 6px;
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
  }
  .chg.good {
    color: var(--success-text);
  }
  .chg.bad {
    color: var(--destructive-text);
  }
  /* The columns of every line: what opens it, its size, the part, its two
   * ratings, its figure, its switch. */
  .sys {
    --line: 14px 26px minmax(0, 1fr) 76px 4rem 26px;
    --rated: 4;
  }
  .flat {
    --line: 26px minmax(0, 1fr) 76px 4rem 26px;
    --rated: 3;
  }
  .plain {
    --line: 14px 26px minmax(0, 1fr) auto 26px;
  }
  .plain.flat {
    --line: 26px minmax(0, 1fr) auto 26px;
  }
  .flat .chev,
  .plain .rated {
    display: none;
  }
  .heads,
  .ln {
    display: grid;
    grid-template-columns: var(--line);
    column-gap: 9px;
  }
  /* Over the two ratings. */
  .heads {
    font-size: 0.6875rem;
    color: var(--text-dim);
  }
  .heads span {
    grid-row: 1;
    grid-column: var(--rated);
    display: flex;
    justify-content: center;
    width: 36px;
    white-space: nowrap;
  }
  .heads span + span {
    justify-self: end;
  }
  /* A group inside a shared panel (Pilot, Turrets): who controls the parts
   * under it, and what they deal. */
  .grp {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 6px 34px 2px 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .grp b {
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  .grp .fig {
    margin-left: auto;
    font-weight: 400;
    color: var(--text-dim);
  }
  /* The guns' power: what the pool gives against what they ask for. */
  .need {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    gap: 8px;
    align-items: center;
    padding: 2px 0 8px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .need .tr {
    height: 5px;
    border-radius: 3px;
    background: color-mix(in oklab, var(--foreground) 14%, transparent);
    overflow: hidden;
  }
  .need .tr i {
    display: block;
    height: 100%;
    background: var(--hue);
  }
  .need .tr i.short {
    background: var(--warning);
  }
  .need b {
    color: var(--text);
  }
  .need small.short {
    color: var(--warning-text);
  }
  .ln {
    align-items: center;
    min-height: 42px;
    margin-inline: -8px;
    padding: 2px 8px;
    border-radius: var(--radius);
  }
  .ln:hover {
    background: color-mix(in oklab, var(--hue) 14%, var(--background));
  }
  .ln.new {
    background: color-mix(in oklab, var(--hue) 20%, var(--background));
  }
  .ln.sel {
    box-shadow: inset 0 0 0 1.5px var(--hue);
  }
  .ln.off .nm,
  .ln.off .fig,
  .ln.off .rated,
  .ln.off .sz {
    opacity: 0.42;
  }
  .chev {
    all: unset;
    display: flex;
    color: var(--text-dim);
    cursor: pointer;
  }
  .sz {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: 700;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 22%, var(--background));
  }
  .sz:empty {
    background: none;
  }
  .sz.locked {
    color: var(--text-dim);
    background: color-mix(in oklab, var(--foreground) 8%, transparent);
  }
  .nm {
    all: unset;
    min-width: 0;
    line-height: 1.3;
  }
  .nm:not(:disabled) {
    cursor: pointer;
  }
  .nm:not(:disabled):hover b {
    color: var(--text-strong);
  }
  .nm b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  /* What was there in the loadout it is compared with. */
  .was {
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  /* One line under the name; a fact that has no room drops whole. */
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    height: 1rem;
    overflow: hidden;
    font-size: 0.75rem;
    line-height: 1rem;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .facts > span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* A part tried as crafted: the one accent mark on its line. */
  .crafted {
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
    color: var(--primary-text);
    white-space: nowrap;
  }
  .rated {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .rt {
    display: grid;
    place-items: center;
    height: 26px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
    font-size: 0.875rem;
    font-weight: 700;
    color: var(--foreground);
  }
  .fig {
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    color: var(--text);
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .ln .fig .chg {
    display: block;
    margin: 0;
  }
  .pw {
    all: unset;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: var(--radius);
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    cursor: pointer;
  }
  .pw:hover {
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
  }
  .pw.offb {
    color: var(--text-faint);
  }
  .racks {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 4px;
    padding: 4px 0 6px;
  }
  .slotchip {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 4px 8px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) 16%, var(--background));
    cursor: pointer;
  }
  .slotchip:hover:not(:disabled) {
    background: color-mix(in oklab, var(--hue) 26%, var(--background));
  }
  .slotchip.sel {
    box-shadow: inset 0 0 0 1.5px var(--hue);
  }
  .slotchip small {
    font-size: 0.6875rem;
    color: var(--text-dim);
  }
  .slotchip b {
    font-size: 0.75rem;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .all {
    all: unset;
    align-self: flex-end;
    padding: 2px 0 4px;
    font-size: 0.8125rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .all:hover {
    text-decoration: underline;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  /* The ratings go before the names do. */
  @container (max-width: 379px) {
    .heads,
    .rated {
      display: none;
    }
    .ln {
      grid-template-columns: 14px 26px minmax(0, 1fr) auto 26px;
    }
    .flat .ln {
      grid-template-columns: 26px minmax(0, 1fr) auto 26px;
    }
  }
</style>
