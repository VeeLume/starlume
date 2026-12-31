<script lang="ts">
  // The star map to move around in (UX board "Map"): the system, a planet
  // with its moons, a globe with what stands on it. Dragging turns it, with
  // the right button or Shift it moves; the wheel zooms on the middle at a
  // planet, in a system on what is under the cursor. The page follows the zoom: close enough to a planet one is there, far enough
  // out one is back in the system. The picture is a canvas, every place on it a button.
  // On a globe one zooms in anywhere without an end (stand.ts): the ground
  // gets finer, and what stands on it does so in 3D.
  import { untrack, type Snippet } from "svelte";
  import type { MapSiteView, OutpostKind, Service } from "$lib/bindings";
  import type { Hologram } from "$lib/maps/outside/draw";
  import { near as nearMark, nearest, scale, whole as wholePlace, type Outside, type OutsideMark } from "$lib/maps/outside/model";
  import { inksOf, type Inks } from "$lib/maps/paint";
  import { gm, isBody, km, type Atlas, type Node } from "$lib/maps/star/atlas";
  import { EYE, LEAST, around, between, framing, hold, homed, inSight, onto, scaleOf, rolled, seenFrom, settled, shift, towards, turner, under, wholeSystem, type View } from "$lib/maps/star/camera";
  import { flightIn, onGround, paintFlight, type Flight, type Way } from "$lib/maps/star/flight";
  import { sunOf } from "$lib/maps/star/daylight";
  import { rocksOf, type GlyphId } from "$lib/maps/star/glyphs";
  import { inPlace, into as within, outOf, type Frame, type Land } from "$lib/maps/star/land";
  import type { Mark } from "$lib/maps/star/layers";
  import { onLeg, paintVoyage, voyageIn, type Voyage } from "$lib/maps/star/voyage";
  import type { Tip } from "$lib/maps/star/panel";
  import { LEAVE, ahead, below, focusOf, goal, home, intoFrom, intoOf, next, pairOf, sideWithMost, standsOn, turnedTo, type At } from "$lib/maps/star/nav";
  import { sceneOf, type Box, type Corner, type Label, type Side } from "$lib/maps/star/scene";
  import { ReliefPainter, gainOf, soilOf, type Relief } from "$lib/maps/star/relief";
  import { paintSky, strongOf } from "$lib/maps/star/sky";
  import { REST, above, axesAt, ballUnder, closeness, footOf, groundUnder, heldBy, inHand, lean, leastPitch, movedBy, nearer, onTheWay, risen, seenIn, standAs, stood, turnedBy, viewOf, type Stand } from "$lib/maps/star/stand";
  import { add, clamp, len, ramp, sub, type Vec } from "$lib/maps/star/vec";
  import Glyph from "./Glyph.svelte";
  import LayerTag from "./LayerTag.svelte";
  import SpotMark from "./SpotMark.svelte";
  import SpotMarks from "./SpotMarks.svelte";
  import StageControls from "./StageControls.svelte";
  import StageFoot from "./StageFoot.svelte";
  import StarTip from "./StarTip.svelte";

  let {
    atlas,
    at,
    kind,
    marks,
    legs,
    went,
    been,
    covered,
    corner,
    tip,
    lit,
    relief,
    onglobe,
    land,
    floats,
    outside,
    trouble,
    spots,
    inside,
    spot,
    pointed,
    onland,
    onplace,
    onspot,
    onopen,
    onaway,
    onpick,
    onenter,
    oninto,
    ondown,
    onup,
    flying,
    onground,
    glows,
    voyage,
    clock,
    left,
    follows,
    rides,
    onfollow,
    resting = false,
    children,
  }: {
    atlas: Atlas;
    at: At;
    kind: OutpostKind | "";
    marks: Map<string, Mark[]>;
    legs: [Node, Node][];
    /** The ways between the places you were at. */
    went: Way[];
    /** How often you were at a place. */
    been: ReadonlyMap<string, number>;
    /** What the panel takes on the right, px. */
    covered: number;
    /** What the legend takes at the top left, px. */
    corner: [number, number];
    /** What to say about a place in short. */
    tip: (n: Node, title: string, of: Node[]) => Tip;
    /** The services the map shows. */
    lit: Service[];
    /** A body's ground, once it is read. */
    relief: (id: string) => Relief | null | undefined;
    /** This body's ground is in the picture. */
    onglobe: (id: string) => void;
    /** The ground close by, of a body, once it is read. */
    land: (body: string) => Land | null | undefined;
    /** A place turned out to stand on no ground. */
    floats: (id: string) => boolean;
    /** What a place looks like, once that is read, and its marks. */
    outside: (id: string) => Outside | null;
    /** It could not be read. */
    trouble: (id: string) => boolean;
    spots: (id: string) => OutsideMark[];
    /** The place on the ground the page is at. */
    inside: Node | null;
    /** The picked row of its panel, and the one pointed at. */
    spot: string;
    pointed: string;
    /** One looks at this spot of a body's ground from close by, or is about to. */
    onland: (body: string, at: Vec) => void;
    /** One is zooming in on this place. */
    onplace: (id: string) => void;
    onspot: (row: string) => void;
    onopen: (site: MapSiteView) => void;
    /** Zoomed out from the place the page is at. */
    onaway: () => void;
    onpick: (n: Node) => void;
    /** Zoomed in as far as this planet. */
    onenter: (n: Node) => void;
    /** Zoomed in on this place as far as the map goes. */
    oninto: (n: Node) => void;
    /** Zoomed in on a moon, or on the planet's ground. */
    ondown: (to: At) => void;
    onup: () => void;
    /** Your ship on this body, and the ways it flew. */
    flying: (body: string) => Flight | null;
    /** A right click on the ground: that spot (m from the body's middle), or
     *  the place there, and where in the picture. */
    onground: (body: Node, spot: Vec, place: Node | null, x: number, y: number) => void;
    /** Where something is there for you. */
    glows: { id: string; hue: string; strong: boolean }[];
    /** Your ship among the planets. */
    voyage: Voyage | null;
    /** What time it is, Unix ms: where there is day depends on it. */
    clock: number;
    /** What is left of its jump by now, Gm. */
    left: () => number;
    /** The map stays on it; */
    follows: boolean;
    /** and right now the camera goes along with its jump. */
    rides: boolean;
    onfollow: (on: boolean) => void;
    /** Something lies over it. */
    resting?: boolean;
    children?: Snippet;
  } = $props();

  let el = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let sheet = $state<HTMLCanvasElement>();
  let w = $state(0);
  let h = $state(0);
  let view = $state.raw<View | null>(null);
  /** Down on the ground of a globe, or on the way there. */
  let stand = $state.raw<Stand | null>(null);
  /** The place whose buildings stand there: the one one is at, else the
   *  nearest one in the picture. */
  let near = $state.raw<Node | null>(null);
  /** What is free between the legend and the panel. */
  const size = $derived({ w: Math.max(200, w - covered - corner[0]), h });
  const system = $derived(atlas.systems.get(at.system)!);
  const focus = $derived(focusOf(atlas, at));
  const globe = $derived(!!focus?.globe);
  const pair = $derived(pairOf(atlas, at));

  // ── Moving ────────────────────────────────────────────────────────────────
  let flight = 0;
  function fly(to: View, ms = 700) {
    cancelAnimationFrame(flight);
    still();
    sides.clear();
    corners.clear();
    const from = view;
    if (!from || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      view = to;
      return;
    }
    const start = performance.now();
    const step = (now: number) => {
      const u = Math.min(1, Math.max(0, now - start) / ms);
      view = between(from, to, u);
      if (u < 1) flight = requestAnimationFrame(step);
    };
    flight = requestAnimationFrame(step);
  }
  // Follows the page: another place flies there, another system or size of
  // the window starts over.
  let was: { atlas: Atlas; at: At; w: number; h: number; inside: Node | null } | null = null;
  /** Got there by zooming: the page follows, and the view only as far as the
   *  planet has to come to the middle. */
  let zoomedTo: { sel: string; stays?: boolean } | null = null;
  /** Until when the flight to an opened planet is not to be zoomed out of its way. */
  let landing = 0;
  /** Back from inside a place: the wheel rests until it is let go of. */
  let arrived = false;
  $effect(() => {
    const now = { atlas, at, w, h, inside };
    if (!w || !h) return;
    untrack(() => {
      const from = was;
      was = now;
      const anew = !view || !from || from.atlas !== atlas || from.at.system !== at.system || from.w !== w || from.h !== h;
      if (anew && inside) return arriveAt(inside);
      if (anew) stand = near = null;
      else if (stand) {
        const [left, ours] = [from.inside && !inside && !away, !!focus?.globe && focus.body.id === stand.body.id];
        away = false;
        zoomedTo = null;
        // The page came along.
        if (inside ? inside.id === stand.node?.id : ours && !left && (from.at.sel === at.sel || at.sel === stand.node?.id || (!at.group && inPicture(at.sel)))) return;
        // Only back in its history it leaves by itself.
        if (left && ours && from.at.sel === at.sel) return climb(() => {});
        if (inside && inPicture(inside.id)) return descend(inside);
        return climb(() => (inside ? descend(inside) : rides ? undefined : fly(next(atlas, home(at.system), at, view!, size))));
      } else if (inside && inside.id !== from.inside?.id) return descend(inside);
      const there = zoomedTo?.sel === at.sel && !at.group;
      const zoomedIn = !zoomedTo?.stays;
      if (from?.at !== at) zoomedTo = null;
      if (view && there && from?.atlas === atlas && from.at.system === at.system && from.w === w && from.h === h) {
        if (at.sel && zoomedIn) fly({ ...goal(atlas, at, view, size), yaw: view.yaw, pitch: view.pitch }, 430);
        return;
      }
      if (view && from?.atlas === atlas && from.at === at && from.w === w && from.h === h) return;
      if (!view || !from || from.atlas !== atlas || from.at.system !== at.system || from.w !== w || from.h !== h) {
        cancelAnimationFrame(flight);
        still();
        sides.clear();
        corners.clear();
        view = goal(atlas, at, from?.at.system === at.system ? view : null, size);
        view = (rides && rideView()) || view;
      } else if (!rides) fly(next(atlas, from.at, at, view, size));
      settling = performance.now() + 1000;
    });
  });
  // ── Along with the ship ───────────────────────────────────────────────────
  /** Closer or farther than the camera would go by itself. */
  let closer = 1;
  /** Until when a flight of the camera is still under way. */
  let settling = 0;
  /** Ship and destination, turned as the system always is. */
  function rideView(): View | null {
    const jump = voyage?.jump;
    if (!jump) return null;
    const [ship, end] = [onLeg(jump, left()), jump.end];
    const open = wholeSystem(system, size);
    if (!ship || !end) return open;
    const to = framing(open, [ship, end], size, 500);
    return { ...to, s: to.s * closer };
  }
  /** Counts on while the ship is in a jump. */
  let moment = $state(0);
  const jumping = $derived(!!voyage?.jump && voyage.system === at.system && !resting);
  $effect(() => {
    if (!jumping) return;
    const every = 50;
    const timer = setInterval(() => (moment = performance.now()), every);
    return () => clearInterval(timer);
  });
  $effect(() => {
    if (!rides) return;
    untrack(() => {
      closer = 1;
      const to = rideView();
      if (view && !stand && to) fly(to, 1200);
      settling = performance.now() + 1200;
    });
  });
  let rode = false;
  $effect(() => {
    const over = rode && !rides;
    rode = rides;
    // Out in space there is nothing around it to look at.
    if (over) untrack(() => void (follows && view && !at.sel && !at.group && fly(wholeSystem(system, size), 1200)));
  });
  $effect(() => {
    if (!moment || !rides) return;
    untrack(() => {
      if (stand) settling = moment + 100;
      const to = moment > settling && view && w && h ? rideView() : null;
      if (to) view = matchMedia("(prefers-reduced-motion: reduce)").matches ? to : towards(view!, to, 0.12);
    });
  });
  /** The ship over the ground of the globe one looks at: it comes to the
   *  middle again before it is out of sight. */
  export function keepShip(body: Node, spot: Vec): boolean {
    if (performance.now() < settling || !view || scene?.globe?.id !== body.id) return false;
    const far = stand ? seenIn(stand, sub(spot, stand.at)) : null;
    const on = add(body.pos, spot, 1e-9);
    const q = stand ? far : { x: seenPoint(on)[0], y: seenPoint(on)[1] };
    const axes = seenFrom(view);
    const ball = axes(body.pos);
    const sight = !!stand || inSight(ball, sub(axes(on), ball));
    if (!q || !sight || Math.hypot(q.x, q.y) > Math.min(size.w, h) * 0.3) {
      lookAt(body, spot);
      settling = performance.now() + 900;
    }
    return true;
  }
  $effect(() => () => {
    cancelAnimationFrame(flight);
    still();
  });
  // The wheel that led here does not zoom on.
  $effect(() => {
    if (!resting) [landing, arrived] = [performance.now() + 450, true];
    untrack(still);
  });

  /** All of where one is; keeps how a system is turned. */
  export function whole() {
    if (!view) return;
    if (rides) {
      onfollow(false);
      return fly(wholeSystem(system, size));
    }
    if (stand?.node) return glideTo(restOf(stand, true));
    if (stand) return climb(() => fly(goal(atlas, at, view!, size)));
    const to = goal(atlas, at, view, size);
    fly(globe ? to : { ...to, yaw: view.yaw, pitch: view.pitch });
  }
  /** Turns a globe to the side that has the most of these. */
  export function turnToMost(offs: Vec[]) {
    if (view && offs.length) fly(turnedTo(view, sideWithMost(offs)), 600);
  }
  const flat = $derived(stand ? inHand(stand, null).pitch > 80 : !!view && view.pitch > 80);
  function fromAbove() {
    if (rides) onfollow(false);
    if (stand) {
      stand = inHand(stand, landAt);
      glideTo({ ...stand, pitch: flat ? REST : 89, slip: 0 }, 400);
    }
    else if (view) fly({ ...view, pitch: flat ? 52 : 90 }, 400);
  }

  const middle = $derived<[number, number]>([corner[0] + size.w / 2, h / 2 + 6]);
  /** Counted from the middle of the view, y up. */
  function local(e: MouseEvent): [number, number] {
    const r = el!.getBoundingClientRect();
    return [e.clientX - r.left - middle[0], middle[1] - (e.clientY - r.top)];
  }
  /** The view held at a spot, not farther from the focus than it reaches. */
  const held = (v: View, spot: [number, number], to: [number, number]) =>
    hold(v, spot, to, focus ? focus.body.pos : [0, 0, 0], focus ? 0.4 : 85);

  /** What the wheel zooms on. It stays the same while the cursor
   *  rests, or moves a little about the place it is at. */
  let aim: { x: number; y: number; on: Node | "middle" | null } | null = null;
  /** Where a node is, from the middle, y up. */
  const seenAt = (n: Node) => seenPoint(n.pos);
  function seenPoint(p: Vec): [number, number] {
    const q = scene!.project(p);
    return [q.x - middle[0], middle[1] - q.y];
  }
  function aimed(e: MouseEvent): Node | "middle" | null {
    if (aim && Math.hypot(e.clientX - aim.x, e.clientY - aim.y) < 8) return aim.on;
    const labels = (scene?.labels ?? []).filter((l) => !l.away && (globe || !l.node.group));
    const [x, y] = local(e);
    const far = (n: Node) => {
      const [nx, ny] = seenAt(n);
      return Math.hypot(nx - x, ny - y);
    };
    const id = (e.target as HTMLElement).closest<HTMLElement>(".node")?.dataset.id;
    let on = (focus ? scene!.labels : labels).find((l) => l.id === id)?.node ?? null;
    if (!on && aim?.on && aim.on !== "middle" && far(aim.on) < 40) on = aim.on;
    if (!on) on = labels.filter((l) => far(l.node) < (l.weight === 1 ? 40 : 24)).sort((a, b) => far(a.node) - far(b.node))[0]?.node ?? null;
    aim = { x: e.clientX, y: e.clientY, on };
    return on;
  }
  /** Zoomed by `k` with what the cursor is at staying there. */
  function onCursor(v: View, k: number, at: [number, number]): View {
    const on = aim?.on ?? null;
    if (on && on !== "middle") return around(v, k, on.pos, seenAt(on));
    if (on) at = [0, 0];
    return held({ ...v, s: v.s * k }, under(v, ...at), at);
  }

  /** What is left to zoom (as a logarithm), and where the cursor is: a notch
   *  of the wheel is a glide, not a jump. */
  let glide = { left: 0, frame: 0, last: 0, at: null as [number, number] | null };
  function still() {
    cancelAnimationFrame(glide.frame);
    glide = { left: 0, frame: 0, last: 0, at: null };
  }
  const GLIDE = 55;
  /** On the middle of the view; with the wheel on what the cursor is at, in a
   *  system also where that is nothing. */
  function zoom(k: number, e?: MouseEvent) {
    if (!view) return;
    if (rides) return void (closer = clamp(closer * k, 0.1, 10));
    const now = performance.now();
    if (now < landing) {
      if (e && arrived && k < 1) landing = Math.max(landing, now + 350);
      return;
    }
    arrived = false;
    leave();
    cancelAnimationFrame(flight);
    if (e) aimed(e);
    else aim = null;
    const by = Math.log(k);
    glide.at = e ? local(e) : null;
    // The other way starts at once.
    glide.left = glide.left * by < 0 ? by : glide.left + by;
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const all = glide.left;
      glide.left = 0;
      return step(Math.exp(all), glide.at);
    }
    if (glide.frame) return;
    glide.last = performance.now();
    glide.frame = requestAnimationFrame(on);
  }
  function on(now: number) {
    const part = Math.abs(glide.left) < 0.002 ? 1 : 1 - Math.exp(-Math.max(0, now - glide.last) / GLIDE);
    const by = glide.left * part;
    glide.left -= by;
    glide.last = now;
    glide.frame = 0;
    if (by) step(Math.exp(by), glide.at);
    if (glide.left) glide.frame = requestAnimationFrame(on);
  }
  function step(k: number, cursor: [number, number] | null) {
    if (!view) return;
    if (stand) return stepAt(k, cursor);
    const open = goal(atlas, at, view, size).s;
    const s = view.s * k;
    if (k < 1 && s < open * LEAVE && !zoomedTo && (focus || pair || at.group)) {
      // From a planet's moons into its system without a jump, past its L1 and L2.
      if (pair || (focus && !globe && !at.group && !focus.body.up)) {
        zoomedTo = { sel: "" };
        // The wheel goes on as it was until the cursor moves.
        if (aim) aim.on = "middle";
      } else still();
      return onup();
    }
    // Moving the map and zooming go together; turning it is about the middle.
    const moving = !!drag && moved && drag.moves;
    const free = !focus && !(drag && moved && !drag.moves);
    const on = free && cursor && !moving ? aim?.on : null;
    const near = ahead(atlas, at, view, size, on === "middle" ? null : (on ?? null));
    const most = focus ? open * 5 : Math.max(open * 6, 4000, (near?.from ?? 0) * 1.2);
    const into = k > 1 && !drag ? inward() : null;
    if (into && globe && grounded(into) && s >= open * 1.15 && sees(into)) {
      takeOver(into);
      return stepAt(k, cursor);
    }
    // Anywhere else on the globe it goes down to the ground as well.
    if (globe && focus && k > 1 && !drag && !zoomedTo && !(into && !grounded(into)) && s >= open * DOWN && relief(focus.body.id) !== null) {
      const on = aim?.on && aim.on !== "middle" && aim.on.up === focus.body.id && aim.on.kind !== "marker" && sees(aim.on) ? aim.on : null;
      const spot = on?.off ? (on.off.map((x) => x * 1e9) as Vec) : ballUnder(view, focus.body, ...(cursor ?? [0, 0]));
      if (spot) {
        takeOver(null, spot);
        // Nothing to go into there: the panel opens it.
        if (on && !on.group && on.id !== at.sel) onpick(on);
        return stepAt(k, cursor);
      }
    }
    if (into && s >= intoFrom(open, most, !focus && !pair)) {
      still();
      return oninto(into);
    }
    // At a body: what the cursor is at, and whether it is one of its own.
    const node = focus && k > 1 && !drag && cursor && aim?.on !== "middle" && aim?.on?.id !== (globe ? focus.body.id : "") ? (aim?.on ?? null) : null;
    const own = node && focus && (node.id === focus.body.id || node.up === focus.body.id) ? node : null;
    const down = k > 1 && !drag && !into && !zoomedTo ? below(atlas, at, node) : null;
    if (down && s >= open * (node ? 2.2 : 4)) {
      still();
      landing = performance.now() + 700;
      return ondown(down);
    }
    // Places still in one heap this close are looked through as a list.
    if (globe && node?.group && s >= most && scene?.labels.some((l) => l.id === node.id)) {
      still();
      return onpick(node);
    }
    const zoomed = { ...view, s: clamp(s, Math.min(view.s, open * (focus ? 0.4 : LEAST)), most) };
    let to: View;
    // Nothing to go into there: the panel opens it, and the view stays.
    const end = globe ? own : free && cursor && !moving && aim?.on !== "middle" ? aim?.on : null;
    if (k > 1 && !drag && !zoomedTo && end && end.id !== at.sel && !end.group && !isBody(end) && end.kind !== "marker" && !intoOf(end) && s >= intoFrom(open, most, !globe)) {
      zoomedTo = { sel: end.id, stays: true };
      onpick(end);
    }
    const by = zoomed.s / view.s;
    if (focus && k < 1 && !drag) to = homed(zoomed, view.s, open * 0.75, focus.body.pos);
    else if (focus && globe) to = own ? onto(view, by, own.pos, focus.body.pos, focus.body.radius / 1e6) : zoomed;
    else if (own) to = around(view, by, own.pos, seenAt(own));
    else if (moving && drag) to = held(zoomed, under(view, ...drag.now), drag.now);
    else if (free && cursor) to = onCursor(view, by, cursor);
    else to = held(zoomed, under(view, 0, 0), [0, 0]);
    view = focus || pair || at.group ? to : settled(to, view.s, open);
    // A drag goes on from here, not from where it began.
    if (drag) drag = { ...drag, x: drag.x + drag.by[0], y: drag.y + drag.by[1], by: [0, 0], from: view, spot: under(view, ...drag.now) };
    if (k > 1 && !drag && !into) arrive(near);
  }
  /** The place one is zooming in on that has an inside: what the cursor is at,
   *  else the picked one of this body. */
  function inward(): Node | null {
    const on = aim?.on;
    // The globe itself is under the cursor nearly everywhere.
    if (on && on !== "middle" && !(globe && on.id === focus?.body.id)) return intoOf(on) ? on : null;
    const n = focus || pair ? atlas.nodes.get(at.sel) : null;
    if (!n || !intoOf(n)) return null;
    // On a globe the cursor may be far from it, at the ground one wants.
    if (globe && glide.at && on !== "middle") {
      const [x, y] = seenAt(n);
      if (Math.hypot(x - glide.at[0], y - glide.at[1]) > BESIDE) return null;
    }
    return n;
  }
  /** The picked place is what one zooms in on from up to so far beside it, px. */
  const BESIDE = 220;
  /** From so much larger than it opens a globe is ground to come down to. */
  const DOWN = 1.6;
  /** Close enough to a planet to be there: it opens, and comes to the middle. */
  function arrive(near: ReturnType<typeof ahead>, zoomedIn = true) {
    if (!view || !near || zoomedTo || view.s < near.from) return;
    if (zoomedIn || near.globe) {
      still();
      landing = performance.now() + (near.globe ? 700 : 450);
    }
    if (!near.globe) zoomedTo = { sel: near.planet.id, stays: !zoomedIn };
    onenter(near.planet);
  }

  const overPanel = (e: Event) => !!(e.target as HTMLElement).closest("[data-panel]");
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      if (overPanel(e)) return;
      e.preventDefault();
      zoom(Math.exp(-e.deltaY * 0.0016), e);
    };
    node.addEventListener("wheel", on, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", on) };
  }
  /** `now` is where the cursor is (from the middle, y up), `by` how far it has
   *  come since `x`, `y`. */
  let drag: { x: number; y: number; from: View; moves: boolean; spot: [number, number]; now: [number, number]; by: [number, number]; at?: Stand } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    leave();
    if (overPanel(e) || !view) return;
    cancelAnimationFrame(flight);
    const now = local(e);
    // From this far it is still the globe one turns.
    if (stand && lean(stand) === 0) handBack();
    if (stand) {
      bound = false;
      owed = 0;
      drag = { x: e.clientX, y: e.clientY, from: view, moves: e.button === 2 || e.shiftKey, spot: [0, 0], now, by: [0, 0], at: stand };
      return;
    }
    drag = { x: e.clientX, y: e.clientY, from: view, moves: e.button === 2 || e.shiftKey, spot: under(view, ...now), now, by: [0, 0] };
  }
  function move(e: PointerEvent) {
    if (!drag || !e.buttons || !view) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    drag.now = local(e);
    drag.by = [dx, dy];
    if (!moved && Math.hypot(dx, dy) < 5) return;
    if (!moved) {
      el?.setPointerCapture(e.pointerId);
      if (rides || (follows && flights?.here)) onfollow(false);
      if (drag.at && stand) drag.at = inHand(stand, landAt);
    }
    moved = true;
    if (drag.at && stand) {
      let to = drag.moves ? movedBy(drag.at, dx, dy, landAt) : turnedBy(drag.at, dx, dy, 4);
      if (drag.moves) {
        to = follow(to, true);
        // The ground bends: it goes on from here.
        drag = { ...drag, x: e.clientX, y: e.clientY, by: [0, 0], at: to };
      }
      return put(above({ ...to, pitch: Math.max(to.pitch, leastPitch(to, landAt)) }, landAt));
    }
    const { from, spot, moves } = drag;
    if (moves && focus && globe) view = shift(from, dx, dy, focus.body.pos, focus.body.radius / 1e6);
    else if (moves) view = held(view, spot, drag.now);
    else if (focus && globe) view = rolled(from, dx, dy, focus.body);
    else view = { ...view, yaw: from.yaw + dx * 0.3, pitch: clamp(from.pitch + dy * 0.25, focus ? -85 : 6, 90) };
  }
  /** A right click that moved the map asks for nothing. */
  let pulled = false;
  function ask(e: MouseEvent) {
    if (overPanel(e)) return;
    e.preventDefault();
    if (pulled || !view || !scene?.globe) return;
    const body = scene.globe;
    const box = el!.getBoundingClientRect();
    const [x, y] = [e.clientX - box.left, e.clientY - box.top];
    const n = system.nodes.get((e.target as HTMLElement).closest<HTMLElement>("[data-id]")?.dataset.id ?? "");
    if (n && n.up === body.id && onGround(n)) return onground(body, spotOf(n), n, x, y);
    const [cx, cy] = [x - middle[0], middle[1] - y];
    const on = stand ? groundUnder(stand, landAt, cx, cy) : null;
    const spot = stand ? on && add(stand.at, on) : ballUnder(view, body, cx, cy);
    if (spot) onground(body, spot, null, x, y);
  }
  /** Look at a spot of a body, m from its middle. */
  export function lookAt(body: Node, spot: Vec) {
    if (stand?.body.id === body.id) {
      put(heldBy(stand, null, spot));
      return glideTo({ ...stand, c: [0, 0, 0] });
    }
    if (view && scene?.globe?.id === body.id) fly(turnedTo(view, spot.map((x) => x * 1e-9) as Vec), 600);
  }
  function up() {
    pulled = moved;
    if (drag?.moves && moved && view && !stand) arrive(ahead(atlas, at, view, size), false);
    drag = null;
    // The click that ends a drag comes right after this and picks nothing; a
    // later one, from the keyboard too, does.
    setTimeout(() => (moved = false));
  }
  function pick(n: Node) {
    if (moved) return;
    if (n.kind === "marker") {
      if (view) fly(turnedTo(view, n.off!), 600);
    } else onpick(n);
  }

  // ── In short, on hover ────────────────────────────────────────────────────
  let over = $state.raw<{ id: string; around: Box } | null>(null);
  let wait: ReturnType<typeof setTimeout> | undefined;
  function enter(e: Event, l: Label) {
    clearTimeout(wait);
    if (drag || l.half >= 60) return;
    const node = e.currentTarget as HTMLElement;
    const show = () => {
      if (!el || !node.isConnected) return;
      const from = el.getBoundingClientRect();
      const parts = [node, ...node.querySelectorAll<HTMLElement>(l.side ? ".name, .tags > span" : ".tags > span")].map((p) => p.getBoundingClientRect());
      const least = (f: (r: DOMRect) => number) => Math.min(...parts.map(f));
      const most = (f: (r: DOMRect) => number) => Math.max(...parts.map(f));
      over = { id: l.id, around: [least((r) => r.left) - from.left, least((r) => r.top) - from.top, most((r) => r.right) - from.left, most((r) => r.bottom) - from.top] };
    };
    // From one place straight to the next there is nothing to wait for.
    if (over) show();
    else wait = setTimeout(show, 180);
  }
  function leave() {
    clearTimeout(wait);
    over = null;
  }
  $effect(() => () => clearTimeout(wait));

  // ── The picture ───────────────────────────────────────────────────────────
  const keep = $derived(at.group?.nodes[0]?.kind === "rock" ? new Set(at.group.nodes.map((n) => n.id)) : null);
  /** The width of the button that is there only with a ship, px. */
  const followed = $derived(voyage ? 68 : 0);
  const blocked = $derived<Box[]>([
    [w - covered, 0, w, h],
    [0, 0, ...corner],
    [0, h - 48, globe ? 250 : 560, h],
    [w - covered - 230 - followed, h - 52, w - covered, h],
  ]);
  const edge = $derived<Box>([corner[0] + 26, 34, w - covered - 84, h - 88]);
  /** Where the names and the tags were in the last picture. */
  const sides = new Map<string, Side>();
  const corners = new Map<string, Corner>();
  // The ground there, and the place that stands on it.
  const landAt = $derived.by(() => {
    const l = stand && land(stand.body.id);
    if (!stand || !l) return null;
    return len(sub(add(stand.at, stand.c), l.at)) < l.reach * 0.6 ? l : null;
  });
  const standsAt = $derived(stand && near ? near.id : "");
  const built = $derived.by(() => {
    const o = standsAt ? outside(standsAt) : null;
    return o?.stands ? (o as Outside & { stands: Frame }) : null;
  });
  // By the place alone: a new list with every move would load it all again.
  const marksAt = $derived(built ? spots(standsAt) : []);
  /** The place is this large in the picture, px. */
  const wide = $derived(stand && built ? sizeOf(stand, built) : 0);
  const shown = $derived(built && landAt ? ramp(wide, 60, 130) : 0);
  const near3d = $derived(stand ? { id: standsAt, body: stand.body, own: built ? 1 - ramp(wide, 24, 70) : 1, others: stand.node ? ramp(EYE / stand.s, 15_000, 40_000) : 1 } : null);
  const from = $derived(voyage?.jump?.start?.join() ?? "");
  const to = $derived(voyage?.jump?.end?.join() ?? "");
  // Not the ship's: names stay where they are while it flies.
  const course = $derived(from && to && voyage?.system === at.system ? ([from, to].map((p) => p.split(",").map(Number)) as [Vec, Vec]) : null);
  const scene = $derived(
    view && w && h && system.nodes.size
      ? sceneOf({ atlas, system, view, w, h, middle, sel: at.sel, kind, keep, marks, legs, glows, course, ship: voyage?.node, went, been, blocked, edge, sides, corners, down: near3d })
      : null,
  );
  // The globe's real ground. It fades in over the made-up one when it comes
  // while one looks, and is simply there when it was read before.
  const seen = $derived(scene?.globe?.id ?? "");
  const ground = $derived(seen ? (relief(seen) ?? null) : null);
  let painter = $state.raw<ReliefPainter | null>(null);
  let shows = $state(0);
  $effect(() => {
    if (!seen) return;
    // Not for a body one only flies past.
    const t = setTimeout(() => onglobe(seen), 120);
    return () => clearTimeout(t);
  });
  let waited = "";
  $effect(() => {
    if (ground || landAt)
      untrack(() => {
        if (!painter || painter.lost) painter = ReliefPainter.make();
      });
    if (!ground) {
      waited = seen;
      shows = 0;
      return;
    }
    if (waited !== seen || matchMedia("(prefers-reduced-motion: reduce)").matches) {
      shows = 1;
      return;
    }
    const start = performance.now();
    let frame = requestAnimationFrame(function on(now) {
      shows = clamp((now - start) / 450, 0, 1);
      if (shows < 1) frame = requestAnimationFrame(on);
    });
    return () => cancelAnimationFrame(frame);
  });
  $effect(() => () => {
    painter?.free();
    holo?.dispose();
  });
  /** The way to the star from the body whose globe it is. */
  const sunny = $derived(scene?.globe ? sunOf(scene.globe, clock) : null);
  let inks: Inks | null = null;
  $effect(() => {
    const ctx = canvas?.getContext("2d");
    if (scene) {
      sides.clear();
      corners.clear();
      for (const l of scene.labels) {
        if (l.side) sides.set(l.id, l.side);
        if (l.corner) corners.set(l.id, l.corner);
      }
    }
    if (!scene || !ctx || !canvas || !el) return;
    const dpr = window.devicePixelRatio || 1;
    const [cw, ch] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    const soil = ground && painter && !painter.lost && shows ? { relief: ground, painter, shows } : null;
    inks ??= inksOf(el);
    paintSky(ctx, scene, at.sel, inks, dpr, soil, around3d(inks, dpr), sunny);
  });

  // ── Down at a place ───────────────────────────────────────────────────────
  // From a globe to a doorstep it is one picture: `view` stays the camera of
  // the map, and `stand` is what moves it.
  /** How far one has zoomed in (as a logarithm) that the ground was not there
   *  for yet: it goes on by that once it is. */
  let owed = 0;
  /** One is on the way to all of the place, as soon as it is read. */
  let bound = false;
  /** It was the zoom that left the place, the page only follows. */
  let away = false;
  const grounded = (n: Node) => intoOf(n) === "outside" && standsOn(n, relief, floats);
  /** On the side of the globe one sees. */
  function sees(n: Node): boolean {
    const body = n.up && system.nodes.get(n.up);
    if (!view || !body) return false;
    const axes = seenFrom(view);
    const ball = axes(body.pos);
    return inSight(ball, sub(axes(n.pos), ball));
  }
  /** One is close by and it is in the picture. */
  function inPicture(id: string): boolean {
    const n = stand && system.nodes.get(id);
    if (!n?.off || n.up !== stand!.body.id) return false;
    const q = seenIn(stand!, sub(n.off.map((x) => x * 1e9) as Vec, stand!.at));
    // Close by one may be lower than the ball: that hides nothing here.
    return !!q && (q.far < 20_000 || sees(n)) && Math.abs(q.x) < size.w * 0.6 && Math.abs(q.y) < h * 0.6;
  }
  /** What there is of the place, m from the spot one is at in the body's
   *  frame; before it is read as much as an outpost usually is. */
  function placeOf(d: Stand): { middle: Vec; radius: number } {
    const o = d.node && d.node.id === standsAt ? built : null;
    return o ? { middle: outOf(o.stands, d.at, o.middle), radius: o.radius } : { middle: [0, 0, 0], radius: 150 };
  }
  /** How large a place is seen, px. */
  function sizeOf(d: Stand, o: Outside & { stands: Frame }): number {
    const q = seenIn(d, outOf(o.stands, d.at, o.middle));
    return q ? (o.radius * EYE) / Math.max(q.far, o.radius) : o.radius * d.s;
  }
  /** All of the place in the picture. */
  function restOf(d: Stand, keep: boolean): Stand {
    const free = { w: size.w, h };
    const o = d.node ? built : null;
    if (!o || !landAt) return { ...d, c: [0, 0, 0], s: Math.min(restScale(d), widest(d)), pitch: Math.max(REST, leastPitch({ ...d, c: [0, 0, 0] }, landAt)), slip: 0 };
    const to = standAs(d, o.stands, wholePlace(o, free), h, keep);
    return { ...to, pitch: Math.max(to.pitch, leastPitch(to, landAt)) };
  }
  /** As close as one comes to bare ground, m: closer by there is nothing more
   *  to see. */
  const BARE = 400;
  /** As close as one gets, px per m; where the ground is still being read
   *  only as far as the globe's looks like some. */
  const widest = (d: Stand) => (landAt ? scale({ ...wholePlace(placeOf(d), size), d: d.node ? nearest(placeOf(d)) : BARE }, h) : (EYE * 12) / (d.body.radius * 1000));
  const restScale = (d: Stand) => scale(wholePlace(placeOf(d), { w: size.w, h }), h);

  function put(d: Stand) {
    stand = d;
    view = viewOf(d);
  }
  const spotOf = (n: Node) => n.off!.map((x) => x * 1e9) as Vec;
  /** The globe's picture goes on as the ground's, at a place or a spot of it. */
  function takeOver(n: Node | null, spot?: Vec) {
    const body = n ? system.nodes.get(n.up!)! : focus!.body;
    stand = stood(view!, n, body, spot ?? spotOf(n!));
    past = owed = 0;
    hold3 = null;
    near = n;
    if (n) onplace(n.id);
  }
  /** On the ground already, on to a place there. */
  function reach(n: Node) {
    stand = heldBy(stand!, n, spotOf(n));
    hold3 = null;
    near = n;
    onplace(n.id);
  }
  // A place that comes into the picture is read by itself, before it is large
  // enough to be drawn, and stands there without having been picked.
  const LOADS = 15;
  const usual = 250;
  const bodyAt = $derived(stand?.body.id ?? "");
  const placesAt = $derived(bodyAt ? [...system.nodes.values()].filter((n) => n.up === bodyAt && n.off && !n.group && grounded(n)) : []);
  const comes = $derived.by(() => {
    if (!stand) return null;
    if (stand.node) return stand.node;
    if (inside && inPicture(inside.id)) return inside;
    const to = add(stand.at, stand.c);
    let best: { n: Node; far: number } | null = null;
    for (const n of placesAt) {
      const spot = spotOf(n);
      const q = seenIn(stand, sub(spot, stand.at));
      if (!q || (usual * EYE) / q.far < LOADS || !inPicture(n.id)) continue;
      // The one that stands there stays until another is clearly closer.
      const far = len(sub(spot, to)) * (n === near ? 0.7 : 1);
      if (!best || far < best.far) best = { n, far };
    }
    return best?.n ?? near;
  });
  $effect(() => {
    const n = comes;
    if (!n || n === untrack(() => near)) return;
    // Not for one that only passes by.
    const t = setTimeout(() => {
      if (!stand) return;
      near = n;
      onplace(n.id);
    }, 200);
    return () => clearTimeout(t);
  });

  /** Moving over the ground, the spot one is at comes along; far enough from
   *  a place one is no longer there. */
  function follow(d: Stand, along = false): Stand {
    if (d.node) {
      const { middle, radius } = placeOf(d);
      if (len(sub(d.c, middle)) < Math.max(radius * 2.5, 700 / d.s)) return d;
      if (inside) {
        away = true;
        onaway();
      }
    }
    return heldBy(d, null, footOf(d, landAt), along);
  }
  function handBack() {
    if (stand) view = risen(stand);
    stand = near = null;
    bound = false;
  }
  // The ground is read ahead of where one gets to: once one looks at a globe,
  // then wherever one is too far from the middle of what there is.
  $effect(() => {
    if (!stand) return;
    const [body, spot, far] = [stand.body.id, add(stand.at, stand.c), EYE / stand.s];
    const l = land(body);
    if (l === null || (l && len(sub(spot, l.at)) < Math.max(100, far * 0.25))) return;
    onland(body, spot);
  });
  $effect(() => {
    const body = globe && !stand ? focus?.body : null;
    if (!body || !relief(body.id) || land(body.id) !== undefined) return;
    const n = atlas.nodes.get(at.sel);
    const t = setTimeout(() => onland(body.id, n?.off && n.up === body.id ? spotOf(n) : [body.radius * 1000, 0, 0]), 250);
    return () => clearTimeout(t);
  });
  function animate(ms: number, on: (u: number) => void, then?: () => void) {
    cancelAnimationFrame(flight);
    still();
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      on(1);
      return then?.();
    }
    const start = performance.now();
    const step = (now: number) => {
      const u = Math.min(1, Math.max(0, now - start) / ms);
      on(u);
      if (u < 1) flight = requestAnimationFrame(step);
      else then?.();
    };
    flight = requestAnimationFrame(step);
  }
  function glideTo(to: Stand, ms?: number, then?: () => void) {
    const from = stand;
    if (!from) return;
    const far = Math.abs(Math.log(to.s / from.s));
    animate(ms ?? clamp(600 + far * 190, 600, 2200), (u) => put(onTheWay(from, to, u)), then);
  }
  /** Down to a place, from wherever one is. */
  function descend(n: Node) {
    if (!view) return;
    if (stand) {
      reach(n);
      bound = true;
      return glideTo(restOf(stand, true));
    }
    const down = () => {
      takeOver(n);
      bound = true;
      glideTo(restOf(stand!, true));
    };
    const near = focus?.globe && focus.body.id === n.up && view.s >= goal(atlas, at, view, size).s * 0.7;
    if (near && sees(n)) return down();
    fly(goal(atlas, at, view, size));
    // `fly` ends by itself; the rest goes on from there.
    const wait = () => {
      if (inside?.id !== n.id) return;
      // One has zoomed down on the way there: at it, or beside it.
      if (stand) {
        if (stand.node?.id === n.id) return;
        if (inPicture(n.id)) return reach(n);
        away = true;
        return onaway();
      }
      if (sees(n) && Math.abs(view!.s / goal(atlas, at, view, size).s - 1) < 0.02) down();
      else later = requestAnimationFrame(wait);
    };
    later = requestAnimationFrame(wait);
  }
  let later = 0;
  /** Back up to where the globe is a globe. */
  function climb(then: () => void) {
    const from = stand!;
    bound = false;
    const open = goal(atlas, { ...home(from.body.system), sel: from.body.id, globe: true }, view, size).s;
    const s = Math.min(from.s, closeness(from, open, 1.25));
    glideTo({ ...from, s, c: [0, 0, 0] }, undefined, () => {
      handBack();
      then();
    });
  }
  /** The map opens at a place: right there, or out of a floor plan, which is
   *  then the picked way in. */
  function arriveAt(n: Node) {
    cancelAnimationFrame(flight);
    still();
    sides.clear();
    corners.clear();
    view = goal(atlas, at, null, size);
    takeOver(n);
    const way = built && landAt ? marksAt.find((m) => m.site?.id === spot) : undefined;
    bound = !built;
    const all = restOf(stand!, true);
    if (!way) return put(all);
    put(closeTo(all, way));
    glideTo(all, 900);
  }
  // Read anew around where one is by now, it is finer, and so higher here and
  // there than it was.
  $effect(() => {
    if (landAt) untrack(() => stand && put(above(stand, landAt)));
  });
  // The ground is read, then its buildings: on to all of it, if that is where
  // one was going. One that turns out to stand on none is not for this map.
  $effect(() => {
    if (!stand) return;
    const [ground, there] = [land(stand.body.id) === null ? null : landAt, built];
    const lost = !!stand.node && floats(stand.node.id);
    untrack(() => {
      if (!stand) return;
      if (ground === null && land(stand.body.id) === null) return handBack();
      if (lost) return handBack();
      if (!ground) return;
      if (bound) {
        glideTo(restOf(stand, true));
        if (there) bound = false;
      } else if (owed) {
        const s = Math.min(stand.s * Math.exp(Math.min(owed, 3)), widest(stand));
        owed = 0;
        glideTo(nearer(stand, s, hold3?.at ?? null), 700);
      }
    });
  });

  function closeTo(d: Stand, m: OutsideMark): Stand {
    if (!built || !landAt) return d;
    const to = standAs(d, built.stands, nearMark(wholePlace(built, { w: size.w, h }), m.at, built), h, false);
    return { ...to, pitch: Math.max(to.pitch, leastPitch(to, landAt)) };
  }
  export function goTo(m: OutsideMark | undefined) {
    if (m && stand) glideTo(closeTo(stand, m));
  }
  function pickSpot(m: OutsideMark) {
    if (moved) return;
    if (m.site) return onopen(m.site);
    if (m.row !== spot) onspot(m.row);
    goTo(m);
  }

  /** What the wheel is at down here: a mark, else the ground; near enough to
   *  the place, or it is the place itself. It stays while the cursor rests. */
  let hold3: { x: number; y: number; at: Vec; on: OutsideMark | null } | null = null;
  function aimedAt(d: Stand, cursor: [number, number] | null): { at: Vec; on: OutsideMark | null } | null {
    if (!cursor) return null;
    const [x, y] = cursor;
    if (hold3 && Math.hypot(hold3.x - x, hold3.y - y) < 8) return hold3;
    const { middle, radius } = placeOf(d);
    const axes = axesAt(d);
    const far = (p: Vec) => {
      const q = seenIn(d, p, axes);
      return q ? Math.hypot(q.x - x, q.y - y) : Infinity;
    };
    const on = built && shown > 0.5 ? (marksAt.map((m) => ({ m, far: far(outOf(built.stands, d.at, m.at)) })).sort((a, b) => a.far - b.far)[0] ?? null) : null;
    const mark = on && on.far < 16 ? on.m : null;
    const close = !d.node || (radius * d.s > 40 && far(middle) < radius * d.s * 1.6);
    const at = mark ? outOf(built!.stands, d.at, mark.at) : ((close && groundUnder(d, landAt, x, y)) || middle);
    hold3 = { x, y, at, on: mark };
    return hold3;
  }
  /** How far the wheel has turned since it came no closer (as a logarithm). */
  let past = 0;
  function stepAt(k: number, cursor: [number, number] | null) {
    // A place the cursor is at, seen from the ground beside it.
    const on = k > 1 && !drag && aim?.on && aim.on !== "middle" ? aim.on : null;
    if (on && on.id !== stand!.node?.id && !inside && on.up === stand!.body.id && !on.group && grounded(on)) reach(on);
    // Or its buildings, which have no label any more.
    else if (k > 1 && !drag && !inside && !stand!.node && near && built && shown > 0.5) {
      const p = groundUnder(stand!, landAt, ...(cursor ?? [0, 0]));
      const { stands, middle, radius } = built;
      if (p && len(sub(p, outOf(stands, stand!.at, middle))) < radius) reach(near);
    }
    let d = stand!;
    bound = false;
    const rest = restScale(d);
    // Between a globe and a place lies nothing to look at: that way is short.
    const empty = Math.min(ramp(Math.log(d.s / closeness(d, goal(atlas, at, view, size).s, 1.5)), 0, 1.5), ramp(Math.log((0.3 * rest) / d.s), 0, 1.5));
    const most = Math.max(widest(d), d.s);
    const s = Math.min(d.s * k ** (1 + (d.node ? 2.4 : 1.2) * Math.max(0, empty)), most);
    past = k > 1 && d.s >= most * 0.999 ? past + Math.log(k) : 0;
    owed = k > 1 && !landAt ? owed + Math.log((d.s * k) / s) : 0;
    const to = k > 1 ? aimedAt(d, cursor) : null;
    if (k > 1 && !drag && d.node && built && landAt && s > scale({ ...wholePlace(built, size), d: built.radius * 0.45 }, h)) {
      const way = inwardAt(d, to, cursor);
      if (way) {
        still();
        return onopen(way);
      }
    }
    d = nearer(d, s, to?.at ?? null);
    if (k < 1 && !drag) {
      // On the way out the place comes back to the middle.
      const { middle } = placeOf(d);
      const back = clamp(k, 0, 1);
      d = { ...d, c: d.c.map((x, i) => middle[i] + (x - middle[i]) * (s < rest ? back : 1)) as Vec };
      const globeOpen = goal(atlas, { ...home(d.body.system), sel: d.body.id, globe: true }, view, size).s;
      if (risen(d).s < globeOpen * 1.1) {
        if (inside) {
          away = true;
          onaway();
        }
        stand = d;
        return handBack();
      }
    }
    put(above(d, landAt));
    if (drag?.at) drag = { ...drag, x: drag.x + drag.by[0], y: drag.y + drag.by[1], by: [0, 0], at: inHand(stand!, landAt) };
    // Higher up it is still partly the globe that is seen, which would turn.
    if (k > 1 && !drag && !d.node && lean(d) === 1) stand = follow(stand!);
    if (k > 1 && !inside && d.node && s > rest * 0.12) oninto(d.node);
    else if (k < 1 && inside && !away && s < rest * 0.07) {
      away = true;
      onaway();
    }
  }
  /** The way in one is zooming in on: what the cursor is on, else what is
   *  beside it, and as close as it goes the nearest. */
  function inwardAt(d: Stand, aim: { on: OutsideMark | null } | null, cursor: [number, number] | null): MapSiteView | null {
    if (aim?.on) return aim.on.site;
    const ways = marksAt.filter((m) => m.site);
    if (past > 0.4) return ways.map((m) => ({ m, far: len(sub(outOf(built!.stands, d.at, m.at), d.c)) })).sort((a, b) => a.far - b.far)[0]?.m.site ?? null;
    const [x, y] = cursor ?? [0, 0];
    const axes = axesAt(d);
    const far = (m: OutsideMark) => {
      const q = seenIn(d, outOf(built!.stands, d.at, m.at), axes);
      return q ? Math.hypot(q.x - x, q.y - y) : Infinity;
    };
    return ways.filter((m) => far(m) < 120).sort((a, b) => far(a) - far(b))[0]?.site ?? null;
  }

  // What stands there, as the picture has it.
  let holo = $state.raw<Hologram | null>(null);
  let starting = false;
  let failed = $state(false);
  $effect(() => {
    if (!stand || holo || starting || !el) return;
    starting = true;
    const css = getComputedStyle(el);
    void import("$lib/maps/outside/draw")
      .then(({ Hologram, inkOf }) => {
        const ink = (name: string) => inkOf(css.getPropertyValue(name));
        holo = new Hologram(document.createElement("canvas"), { dark: ink("--holo-dark"), lit: ink("--holo-lit"), line: ink("--holo-line") });
      })
      .catch((e) => {
        console.error("the hologram does not start", e);
        failed = true;
      });
  });
  /** What comes in: the ground around it, and its shapes. */
  let come = $state({ land: 0, built: 0 });
  function fadeIn(what: "land" | "built", ms: number) {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      come[what] = 1;
      return;
    }
    const start = performance.now();
    come[what] = 0;
    let frame = requestAnimationFrame(function on(now) {
      come[what] = clamp((now - start) / ms, 0, 1);
      if (come[what] < 1) frame = requestAnimationFrame(on);
    });
    return () => cancelAnimationFrame(frame);
  }
  const grown = $derived(!!landAt && !!holo);
  $effect(() => {
    if (grown) return untrack(() => fadeIn("land", 450));
  });
  $effect(() => {
    if (!holo) return;
    if (!built) return holo.clear();
    holo.load(
      built,
      marksAt.map((m) => m.at),
    );
    return untrack(() => fadeIn("built", 600));
  });
  let inView = $state.raw<boolean[]>([]);
  let looked = 0;
  let look: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => {
    clearTimeout(look);
    cancelAnimationFrame(later);
  });
  async function sight() {
    looked = performance.now();
    const now = await holo?.sight();
    if (now) inView = now;
  }
  /** As the globe has it, or about so until that is read: how high its ground
   *  usually is, and how steep. */
  const guess = (l: Land) => ({ usual: l.spans[0], steep: 0.05, tinted: l.tinted, frozen: l.frozen, gain: gainOf(l.tints) }) satisfies Partial<Relief>;
  /** Paints the place and the ground around it as large as the picture. */
  function around3d(inks: Inks, dpr: number) {
    const d = stand;
    if (!d || !landAt || !holo || !painter || !view || !scene) return null;
    const soil = ground ?? guess(landAt);
    const [right, up, off] = axesAt(d).map((a) => inPlace(landAt, a));
    const towards = off.map((x) => -x) as Vec;
    const far = EYE / d.s;
    const eye = within(landAt, d.at, d.c).map((x, i) => x + towards[i] * far) as Vec;
    const r = (d.body.radius / 1e6) * view.s;
    const spot = seenFrom(view)(d.body.pos);
    holo.resize(w, h, dpr);
    holo.draw(
      { eye, axes: [right, up, towards], focal: EYE, middle, depth: [far * 0.05, far + landAt.radius * 0.7] },
      { land: landAt, place: built?.stands ?? null, usual: soil.usual, soil: soilOf(soil, d.body.hue, strongOf(d.body), r, painter.rgb, inks, sunny && turner(view)(sunny)), middle: spot, r, shows: come.land },
      come.built,
    );
    if (shown) {
      clearTimeout(look);
      if (performance.now() - looked > 200) void sight();
      else look = setTimeout(sight, 120);
    }
    return { canvas: holo.canvas, level: len(landAt.at) / landAt.radius - 1 };
  }
  // On a sheet of its own: the ship moves four times a second, and the
  // picture under it is not painted again for that.
  const flights = $derived(scene?.globe ? flying(scene.globe.id) : null);
  $effect(() => {
    const ctx = sheet?.getContext("2d");
    if (!ctx || !sheet || !el) return;
    const dpr = window.devicePixelRatio || 1;
    const [cw, ch] = [Math.round(w * dpr), Math.round(h * dpr)];
    if (sheet.width !== cw) sheet.width = cw;
    if (sheet.height !== ch) sheet.height = ch;
    inks ??= inksOf(el);
    paintFlight(ctx, flights && scene?.globe ? flightIn(scene.view, scene.project, scene.globe, flights) : null, inks, dpr);
    // Known over the ground it is drawn there already.
    if (!scene || !voyage || stand || flights?.here) return;
    void moment;
    paintVoyage(ctx, voyageIn(scene, voyage, voyage.jump ? onLeg(voyage.jump, left()) : voyage.pos), inks, dpr);
  });
  const spotAt = $derived.by(() => {
    const [d, o] = [stand, built];
    const axes = d && axesAt(d);
    return (p: Vec) => {
      const q = d && o && axes ? seenIn(d, outOf(o.stands, d.at, p), axes) : null;
      return q && { x: middle[0] + q.x, y: middle[1] - q.y };
    };
  });
  const hasSpot = (k: OutsideMark["kind"]) => marksAt.some((m) => m.kind === k);

  // ── What one waits for ────────────────────────────────────────────────────
  // It is said where it will be, over the picture: nothing moves.
  const waits = $derived.by(() => {
    if (!stand) return globe && focus && relief(focus.body.id) === undefined ? { what: `Loading the surface of ${focus.body.name}`, x: middle[0], y: h - 64 } : null;
    const what = !landAt ? "Loading the ground" : near && !outside(near.id) && !trouble(near.id) && inPicture(near.id) ? "Loading the buildings" : "";
    const q = what && seenIn(stand, near && landAt ? sub(spotOf(near), stand.at) : stand.node ? [0, 0, 0] : stand.c);
    if (!q) return null;
    return { what, x: clamp(middle[0] + q.x, corner[0] + 110, w - covered - 110), y: clamp(middle[1] - q.y, 60, h - 110) + 30 };
  });

  const hovered = $derived(over && scene?.labels.find((l) => l.id === over?.id));

  const bar = $derived(view ? scaleOf(view.s) : 1);
  const has = (k: Node["kind"]) => system.places.some((p) => p.kind === k);
  const key = $derived<{ name: string; glyph: GlyphId; hue: string }[]>(
    globe
      ? []
      : [
          { name: "Jump point", glyph: "gateway" as const, hue: "--hue-teal" },
          { name: "Station", glyph: "station" as const, hue: "--text" },
          { name: "City", glyph: "city" as const, hue: "--text-strong" },
          { name: rocksOf(at.system).slice(0, -1), glyph: "rock" as const, hue: "--text-dim" },
        ].filter((k) => has(k.glyph)),
  );
</script>

<div
  class="stage"
  bind:this={el}
  bind:clientWidth={w}
  bind:clientHeight={h}
  use:wheel
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  oncontextmenu={ask}
  role="presentation"
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  <canvas bind:this={sheet} class="sheet" aria-hidden="true"></canvas>
  {#each scene?.labels ?? [] as l (l.id)}
    <button
      type="button"
      class="node w{l.weight} {l.side ?? 'r'}"
      class:quiet={!l.side}
      class:away={l.away}
      class:lit={l.lit}
      class:hidden={l.half >= 60}
      class:on={l.id === at.sel}
      data-id={l.id}
      style="left: {(l.x - l.half).toFixed(1)}px; top: {(l.y - l.half).toFixed(1)}px; width: {(l.half * 2).toFixed(1)}px; height: {(l.half * 2).toFixed(1)}px; --gap: {l.gap.toFixed(1)}px; z-index: {l.layer}"
      aria-label={l.title}
      aria-pressed={l.id === at.sel}
      onclick={() => pick(l.node)}
      onpointerenter={(e) => enter(e, l)}
      onpointerleave={leave}
      onfocus={(e) => e.currentTarget.matches(":focus-visible") && enter(e, l)}
      onblur={leave}
    >
      <span class="name">{l.name}{#if l.note}<small>{l.note}</small>{/if}</span>
      {#if l.tags.length}
        <span class="tags" style="left: {l.badge[0].toFixed(1)}px; top: {l.badge[1].toFixed(1)}px">
          {#each l.tags as t (t.left)}
            <span style="left: {t.left}px"><LayerTag layer={t.layer} text={t.text} icon={t.icon} paths={t.paths} /></span>
          {/each}
        </span>
      {/if}
    </button>
  {/each}

  {#if shown}
    <SpotMarks marks={marksAt} seen={inView} sel={spot} over={pointed} room={[w - covered, h]} shows={shown} at={spotAt} onpick={pickSpot} />
  {/if}
  {#if waits}
    <p class="waits" role="status" style="left: {waits.x.toFixed(1)}px; top: {waits.y.toFixed(1)}px"><span aria-hidden="true"></span>{waits.what}</p>
  {/if}
  {#if failed && stand}<p class="failed">The 3D view does not start on this computer.</p>{/if}

  {#if over && hovered}
    <StarTip {lit} tip={tip(hovered.node, hovered.title, hovered.of)} around={over.around} room={[8, 8, w - covered - 8, h - 8]} />
  {/if}

  <StageFoot left={12} right={covered + 216 + followed} length={bar >= 0.99 ? gm(bar) : bar < 1e-6 ? `${Math.round(bar * 1e9)} m` : km(bar * 1e6)} width={view ? bar * view.s : 0}>
    {#if inside && stand}
      {#if hasSpot("hangar")}<span><SpotMark kind="hangar" key />Hangar</span>{/if}
      {#if hasSpot("pad")}<span><SpotMark kind="pad" key />Landing pad</span>{/if}
      {#if hasSpot("docking")}<span><SpotMark kind="docking" key />Docking port</span>{/if}
    {/if}
    {#each key as k (k.name)}<span><Glyph id={k.glyph} hue={k.hue} />{k.name}</span>{/each}
    <span
      ><svg class="mouse" viewBox="0 0 24 24" aria-hidden="true"
        ><path d="M12 2a6 6 0 0 1 6 6v8a6 6 0 0 1-12 0V8a6 6 0 0 1 6-6zM12 2v8M6 10h12" /><path class="button" d="M12.8 3.2A5 5 0 0 1 17 8v1.2h-4.2z" /></svg
      >Move</span
    >
  </StageFoot>
  <StageControls right={covered} whole="Show everything. Drag to turn, right drag or Shift and drag to move" onwhole={whole} onzoom={(k) => zoom(k)}>
    {#if voyage}<button type="button" aria-pressed={follows} data-tip="Keep the map on your ship" onclick={() => onfollow(!follows)}>Follow</button>{/if}
    <button type="button" aria-pressed={flat} onclick={fromAbove}>From above</button>
  </StageControls>
  {@render children?.()}
</div>

<style>
  .stage {
    --holo-dark: color-mix(in srgb, var(--hue-sky) 9%, var(--bg-sunk));
    --holo-lit: color-mix(in srgb, var(--hue-sky) 68%, var(--bg-sunk));
    --holo-line: color-mix(in srgb, var(--hue-sky) 55%, var(--text-strong));
    position: absolute;
    inset: 0;
    overflow: hidden;
    touch-action: none;
    cursor: grab;
    user-select: none;
  }
  .stage:active {
    cursor: grabbing;
  }
  .sheet {
    pointer-events: none;
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
  }

  .waits {
    position: absolute;
    z-index: 7;
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 5px 12px 5px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    box-shadow: var(--shadow-panel);
    font-size: 0.8rem;
    white-space: nowrap;
    color: var(--text);
    pointer-events: none;
    transform: translateX(-50%);
    /* What is there at once needs no word. */
    animation: come 0.2s 0.15s backwards;
  }
  .waits span {
    width: 14px;
    height: 14px;
    border: 2px solid color-mix(in srgb, var(--primary) 30%, transparent);
    border-top-color: var(--primary);
    border-radius: 50%;
    animation: turn 0.8s linear infinite;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
  .failed {
    position: absolute;
    left: 0;
    right: 344px;
    top: 45%;
    text-align: center;
    color: var(--text-dim);
  }
  /* A place: a button over its symbol, the name on the side that is free. */
  .node {
    all: unset;
    box-sizing: border-box;
    position: absolute;
    border-radius: 999px;
    cursor: pointer;
  }
  .node:not(.hidden):hover {
    z-index: 6 !important;
  }
  .node:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .name {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: 1px;
    width: max-content;
    font-size: 0.78rem;
    line-height: 1.25;
    color: var(--text-dim);
    text-shadow:
      0 0 3px var(--bg-sunk),
      0 0 3px var(--bg-sunk),
      0 1px 2px var(--bg-sunk);
  }
  /* The name is part of the button, and so is what lies between. */
  .name::before {
    content: "";
    position: absolute;
    inset: -4px -6px;
  }
  .r .name::before {
    left: calc(var(--gap) * -1);
  }
  .l .name::before {
    right: calc(var(--gap) * -1);
  }
  .b .name::before {
    top: calc(var(--gap) * -1);
  }
  .t .name::before {
    bottom: calc(var(--gap) * -1);
  }
  .name small {
    font-size: 0.75rem;
    font-weight: normal;
    color: var(--primary-text);
  }
  .away .name small {
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .w1 .name {
    font-size: 0.9rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .w2 .name {
    color: var(--text);
  }
  .lit .name {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .w4 .name {
    font-family: var(--font-mono);
    font-size: 0.72rem;
  }
  .node:hover .name,
  .on .name {
    color: var(--text-strong);
  }
  .r .name {
    left: calc(100% + var(--gap));
    top: 50%;
    transform: translateY(-50%);
  }
  .l .name {
    right: calc(100% + var(--gap));
    top: 50%;
    transform: translateY(-50%);
    align-items: flex-end;
  }
  .b .name {
    top: calc(100% + var(--gap));
    left: 50%;
    transform: translateX(-50%);
    align-items: center;
  }
  .t .name {
    bottom: calc(100% + var(--gap));
    left: 50%;
    transform: translateX(-50%);
    align-items: center;
  }
  /* No room for the name: hovering tells it. A globe fills the picture, and
     the panel names it. */
  .quiet .name,
  .hidden .name {
    display: none;
  }

  .tags {
    position: absolute;
    height: 18px;
  }
  .tags > span {
    position: absolute;
    top: 0;
  }
  .mouse .button {
    fill: var(--text);
    stroke: none;
  }
</style>
