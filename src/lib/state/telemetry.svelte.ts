// The game's local telemetry stream (telemetry.rs): where the connection
// stands, the current snapshot (balance, vehicle, vitals, last events),
// whether the variable that makes a 4.10 game serve it is installed, and per
// channel whether the two user.cfg lines a 5.0 game needs are in.
//
// The state lives Rust-side; this store mirrors it (frontend rules 1, 6).
// The backend announces changes with `telemetry:changed` (rule 5), already
// throttled to state changes; a focus re-read catches up after a suspension.
// Loopback only: no online gate, its own opt-in (`telemetry_enabled`).

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { untrack } from "svelte";
import {
  commands,
  type AppError,
  type Result,
  type TelemetryChannelView,
  type TelemetryEnvState,
  type TelemetryView,
} from "$lib/bindings";

let _view = $state<TelemetryView | null>(null);
let _env = $state<TelemetryEnvState | null>(null);
let _channels = $state<TelemetryChannelView[] | null>(null);
let _error = $state("");

export const telemetryStore = {
  /** `null` = not read yet. */
  get view() {
    return _view;
  },
  get status() {
    return _view?.status ?? "off";
  },
  get snapshot() {
    return _view?.snapshot ?? null;
  },
  /** The variable install; `null` = not read yet. */
  get env() {
    return _env;
  },
  /** The user.cfg lines per installed channel; `null` = not read yet. */
  get channels() {
    return _channels;
  },
  get error() {
    return _error;
  },
};

/** Status + snapshot: a memory read Rust-side. A status change re-reads the
 *  channels: the game saves its passphrase on a start, which moves it. */
export async function loadTelemetry(): Promise<void> {
  const before = _view?.status;
  _view = await commands.telemetryState();
  if (before !== undefined && before !== _view.status && _channels !== null) {
    void loadTelemetryChannels();
  }
}

function take<T>(result: Result<T, AppError>, apply: (data: T) => void): void {
  if (result.status === "ok") {
    apply(result.data);
    _error = "";
  } else {
    _error = result.error.message;
  }
}

/** Is the variable set for the Windows user (a registry read)? */
export async function loadTelemetryEnv(): Promise<void> {
  take(await commands.telemetryEnvStatus(), (d) => (_env = d));
}

/** Set the variable for the Windows user. */
export async function installTelemetryEnv(): Promise<void> {
  take(await commands.telemetryEnvInstall(), (d) => (_env = d));
}

/** Remove the variable again (only what the install set). */
export async function uninstallTelemetryEnv(): Promise<void> {
  take(await commands.telemetryEnvUninstall(), (d) => (_env = d));
}

/** The user.cfg lines and the passphrase, per installed channel (file and
 *  registry reads). */
export async function loadTelemetryChannels(): Promise<void> {
  take(await commands.telemetryCfgStatus(), (d) => (_channels = d));
}

function putChannel(next: TelemetryChannelView): void {
  const list = _channels ?? [];
  _channels = list.some((c) => c.channel_key === next.channel_key)
    ? list.map((c) => (c.channel_key === next.channel_key ? next : c))
    : [...list, next];
}

/** Write the two lines into a channel's user.cfg. */
export async function installTelemetryCfg(channelKey: string): Promise<void> {
  take(await commands.telemetryCfgInstall(channelKey), putChannel);
}

/** Take them out again (only what the install wrote). */
export async function uninstallTelemetryCfg(channelKey: string): Promise<void> {
  take(await commands.telemetryCfgUninstall(channelKey), putChannel);
}

let _watchers = 0;
let _unlisten: Promise<UnlistenFn> | null = null;
const onFocus = () => {
  void loadTelemetry();
  void loadTelemetryEnv();
  // Only once a surface asked for them (Settings): the overlay never does.
  if (_channels !== null) void loadTelemetryChannels();
};

/** Keep the store current while a surface shows it. Returns the stop function.
 *  Untracked: a load reads the state it is about to replace, and an effect
 *  that calls this would run again with every answer, without end. */
export function watchTelemetry(): () => void {
  if (_watchers++ === 0) {
    _unlisten = listen("telemetry:changed", () => void loadTelemetry());
    window.addEventListener("focus", onFocus);
    untrack(onFocus);
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    if (--_watchers === 0) {
      void _unlisten?.then((u) => u());
      _unlisten = null;
      window.removeEventListener("focus", onFocus);
    }
  };
}
