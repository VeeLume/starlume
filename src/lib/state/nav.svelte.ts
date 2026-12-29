// Your ship on the Map: where Rust has it (nav.rs), the point it flies to,
// and where you have been. The state lives Rust-side; while the map is open
// the page asks for it a few times a second, and announces nothing itself.

import { commands, type CourseView, type FlownView, type Here, type InSpace, type StayView, type Target, type TelemetryStatus, type Way } from "$lib/bindings";
import type { Vec } from "$lib/maps/star/vec";
import { settingsStore } from "./settings.svelte";
import { loadTelemetry, telemetryStore } from "./telemetry.svelte";

const FLYING = 250;
const RESTING = 1500;

let _here = $state.raw<Here | null>(null);
let _target = $state.raw<Target | null>(null);
let _way = $state.raw<Way | null>(null);
let _missed = $state<number | null>(null);
let _track = $state.raw<Vec[]>([]);
let _trackId = 0;
let _trail = $state.raw<{ sessions: StayView[][]; flown: FlownView[] } | null>(null);
let _asked = 0;
let _space = $state.raw<InSpace | null>(null);
/** When it was read, and how fast the jump goes, Gm a millisecond. */
let _read = 0;
let _pace = 0;
/** The way flown that ended last: the trail has one more then. */
let _ended = $state(0);
let _pad = $state<string | null>(null);
let _drive = $state<string | null>(null);
let _course = $state.raw<CourseView | null>(null);

export const navStore = {
  /** `null`: nothing says where your ship is. */
  get here() {
    return _here;
  },
  get target() {
    return _target;
  },
  get way() {
    return _way;
  },
  /** How far off it was when a point was last known for certain, m. */
  get missed() {
    return _missed;
  },
  /** The way flown since the position is known. */
  get track() {
    return _track;
  },
  /** Counts the ways that ended. */
  get ended() {
    return _ended;
  },
  get trail() {
    return _trail;
  },
  /** Where it is among the planets, its jump, its range. */
  get space() {
    return _space;
  },
  /** The landing pad the ship needs; `null`: nobody says. */
  get pad() {
    return _pad;
  },
  /** The quantum drive it has fitted; `null`: not known yet, or crafted. */
  get drive() {
    return _drive;
  },
  /** The course that is set, until its jump begins. */
  get course() {
    return _course;
  },
  /** What is left of the jump by now, Gm: it goes on between two readings. */
  left(): number {
    const left = _space?.jump?.left ?? 0;
    return Math.max(0, left - _pace * Math.min(performance.now() - _read, 2 * FLYING));
  },
  /** What tracking lacks, in the user's settings. */
  get lacks(): "settings" | "game" | null {
    const s = settingsStore.current;
    if (s && !s.telemetry_enabled) return "settings";
    return (telemetryStore.status satisfies TelemetryStatus) === "connected" ? null : "game";
  },
};

async function read(): Promise<void> {
  const v = await commands.navState(_trackId, _track.length);
  if (v.track !== _trackId) {
    if (_track.length > 2) _ended++;
    _trackId = v.track;
    _track = v.points as Vec[];
  } else if (v.points.length) _track = [..._track, ...(v.points as Vec[])];
  // The same again draws nothing anew.
  if (JSON.stringify(v.here) !== JSON.stringify(_here)) _here = v.here;
  if (JSON.stringify(v.target) !== JSON.stringify(_target)) _target = v.target;
  if (JSON.stringify(v.way) !== JSON.stringify(_way)) _way = v.way;
  _missed = v.missed;
  _pad = v.pad;
  _drive = v.drive;
  if (JSON.stringify(v.course) !== JSON.stringify(_course)) _course = v.course;
  const now = performance.now();
  const [was, jump] = [_space?.jump, v.space.jump];
  _pace = was && jump && was.all === jump.all && now > _read ? Math.max(0, (was.left - jump.left) / (now - _read)) : 0;
  _read = now;
  if (JSON.stringify(v.space) !== JSON.stringify(_space)) _space = v.space;
}

/** Keep it current while the map is open. */
export function watchNav(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let open = true;
  const on = async () => {
    await read().catch((e) => console.warn("no position", e));
    if (open) timer = setTimeout(on, _here || _space?.jump ? FLYING : RESTING);
  };
  void loadTelemetry();
  void on();
  return () => {
    open = false;
    clearTimeout(timer);
  };
}

/** Fly to a spot of a body, m from its middle; `null`: nowhere any more. */
export async function flyTo(target: Target | null): Promise<void> {
  await commands.navFlyTo(target);
  await read();
}
/** Your ship is there. */
export async function shipIsAt(channel: string, body: string, at: Vec): Promise<void> {
  const result = await commands.navHere(channel, body, at);
  if (result.status === "error") console.warn(result.error.message);
  await read();
}
/** Where you have been in the last `days`, 0 for the last session. */
export async function loadTrail(channel: string, days: number): Promise<void> {
  const mine = ++_asked;
  const result = await commands.starTrail(channel, days);
  if (mine !== _asked) return;
  if (result.status === "ok") _trail = result.data;
  else console.warn(result.error.message);
}
