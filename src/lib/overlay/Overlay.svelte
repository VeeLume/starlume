<script lang="ts">
  // Everything over the game, each at its place on a screen of this size. The
  // overlay window draws the game's own state with it, the Overlay page its
  // examples. What is switched off is left out here.
  import type { AppSettings } from "$lib/bindings";
  import NavPlate from "$lib/maps/way/NavPlate.svelte";
  import { heightOf } from "$lib/maps/way/plate";
  import LivePlate from "$lib/modules/mining/LivePlate.svelte";
  import RockPlate from "$lib/modules/mining/RockPlate.svelte";
  import CallSign from "./CallSign.svelte";
  import { callOf, flightWarnings } from "./calls";
  import Glass from "./Glass.svelte";
  import NeedsStrip from "./NeedsStrip.svelte";
  import { isOn, shows } from "./pieces";
  import type { Shown } from "./shown";
  import { type Places, type SpotId, spotOf, SPOTS } from "./spots";
  import StopsPlate from "./StopsPlate.svelte";

  let {
    shown,
    settings,
    places,
    screen,
    dark,
    only = null,
    picked = null,
    onbox,
    ondown,
    onnudge,
  }: {
    shown: Shown;
    settings: AppSettings;
    /** Those of the ship (setups.ts); while one is dragged they are ahead of
     *  the settings. */
    places: Places;
    screen: { w: number; h: number };
    /** How bright the game is behind each, 0 to 1. */
    dark: Partial<Record<SpotId, number>>;
    /** Just this one. */
    only?: SpotId | null;
    picked?: SpotId | null;
    onbox?: (id: SpotId, box: DOMRect | null) => void;
    ondown?: (id: SpotId, e: PointerEvent) => void;
    onnudge?: (id: SpotId, dx: number, dy: number) => void;
  } = $props();

  const call = $derived(
    callOf(shown, [...flightWarnings(settings), ...(isOn("air", settings) ? (["air"] as const) : [])], shows("air", "health", settings)),
  );
  const hidden = $derived(settings.overlay_nav.hidden ?? []);
  /** Without a target the course is only the height, if there is one to say. */
  const course = $derived.by(() => {
    const v = isOn("course", settings) ? shown.nav : null;
    return v && v.name === null && (hidden.includes("height") || !heightOf(v.height)) ? null : v;
  });
  const alone = $derived(course !== null && course.name === null);

  const up = (id: SpotId) => only === null || only === id;
  const at = (id: SpotId) => spotOf(id, places, screen);
  const of = (id: SpotId) => ({ id, place: at(id), dark: dark[id] ?? 0, picked: picked === id, onbox, ondown, onnudge });
  const middle = (p: { left: number; top: number; s: number }, w: number) => ({ ...p, left: p.left + (w * p.s) / 2 });
</script>

{#if up("rock") && shown.rock && isOn("rock", settings)}
  <Glass {...of("rock")} width={SPOTS.rock.w} label="Rock">
    <RockPlate {...shown.rock} />
  </Glass>
{/if}
{#if up("laser") && shown.laser && isOn("laser", settings)}
  <Glass {...of("laser")} width={SPOTS.laser.w} faded={shown.laser.lost} label="Laser">
    <LivePlate data={shown.laser} />
  </Glass>
{/if}
{#if up("course") && course}
  <Glass
    {...of("course")}
    place={alone ? middle(at("course"), SPOTS.course.w) : at("course")}
    mid={alone}
    width={alone ? undefined : SPOTS.course.w}
    label="Course"
  >
    <NavPlate view={course} {hidden} warned={flightWarnings(settings)} />
  </Glass>
{/if}
{#if up("stops") && shown.stops && isOn("stops", settings)}
  <Glass {...of("stops")} width={SPOTS.stops.w} label="Stopping distance">
    <StopsPlate view={shown.stops} sides={shows("stops", "sides", settings)} />
  </Glass>
{/if}
{#if up("needs") && shown.needs && isOn("needs", settings)}
  <Glass {...of("needs")} label="Thirst and hunger">
    <NeedsStrip view={shown.needs} />
  </Glass>
{/if}
{#if up("warnings") && call}
  <Glass {...of("warnings")} mid label={call.word} role="alert">
    <CallSign {call} />
  </Glass>
{/if}
