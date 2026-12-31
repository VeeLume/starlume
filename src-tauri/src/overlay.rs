//! The overlay over the game (decision 01a20c94): one transparent,
//! click-through, always-on-top webview window that layers draw into.
//!
//! **When it shows.** While the game can be seen where the layers draw
//! (board Overlay2Screens): from the game coming to the foreground until it
//! is minimised or another window in front covers the [`areas`] of its
//! picture. Starlume on another screen, or beside the game on the same one,
//! leaves it up (2026-11-26 playtest: tabbing out to the Calculator hid
//! it). A WinEvent hook on foreground changes, and one on the front
//! window's moves while that isn't the game, decide it (no poll, nothing
//! runs while windows stay put). When the game's process ends the window closes, not
//! hides: its WebView2 is ~190 MB commit while it exists (the spike's
//! numbers, in the decision), outside play it costs nothing. One thread per
//! game run waits on the process handle for that; it never polls.
//!
//! **Window rules** (the spike's findings): built hidden and shown once the
//! page has painted; never focusable, clicks pass through; 1 px short of the
//! monitor (an exact cover counts as fullscreen and loses transparency); no
//! Windows 11 border, rounded corners or open animation.
//!
//! **Debug mode.** Dev builds can point it elsewhere
//! ([`AppSettings::overlay_debug`]): always shown on the primary monitor, or
//! following another program's window (notepad.exe by default), so layers
//! can be built and the show/hide tried without the game. Release builds
//! ignore the setting.

use std::sync::{Mutex, OnceLock};

use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
    webview::PageLoadEvent,
};

use crate::AppState;
use crate::settings::AppSettings;

pub(crate) const OVERLAY: &str = "overlay";
const GAME_EXE: &str = "StarCitizen.exe";

/// Where a dev build shows the overlay instead of over the game.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize, specta::Type,
)]
#[serde(rename_all = "snake_case")]
pub enum OverlayDebugMode {
    /// Over the game, as in release.
    #[default]
    Off,
    /// Always shown, on the primary monitor.
    Always,
    /// Over another program's window ([`OverlayDebug::exe`]).
    Follow,
}

/// The overlay's debug mode ([`AppSettings::overlay_debug`]); dev builds only.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayDebug {
    pub mode: OverlayDebugMode,
    /// The program `Follow` shows over, by file name (`notepad.exe`).
    pub exe: String,
}

impl Default for OverlayDebug {
    fn default() -> Self {
        Self {
            mode: OverlayDebugMode::Off,
            exe: "notepad.exe".into(),
        }
    }
}

/// What the overlay follows right now.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    Off,
    Always,
    /// Shown while this program's window is in the foreground.
    Exe(String),
}

fn target_of(settings: &AppSettings) -> Target {
    if !settings.overlay_enabled {
        return Target::Off;
    }
    if cfg!(debug_assertions) {
        let debug = &settings.overlay_debug;
        match debug.mode {
            OverlayDebugMode::Always => return Target::Always,
            OverlayDebugMode::Follow if !debug.exe.trim().is_empty() => {
                return Target::Exe(debug.exe.trim().to_string());
            }
            _ => {}
        }
    }
    Target::Exe(GAME_EXE.into())
}

/// How large a piece of the overlay is.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize, specta::Type,
)]
#[serde(rename_all = "snake_case")]
pub enum OverlaySize {
    Small,
    #[default]
    Normal,
    Large,
}

impl OverlaySize {
    /// As `spots.ts` has it.
    fn scale(self) -> f32 {
        match self {
            Self::Small => 0.85,
            Self::Normal => 1.0,
            Self::Large => 1.15,
        }
    }
}

/// Where the player put a piece, and how large it is.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayPlace {
    /// Its top left corner (the warnings': the middle of their top edge), in
    /// px of a 2560x1440 picture. `None`: its own place.
    pub at: Option<[f32; 2]>,
    pub size: OverlaySize,
}

/// Where pieces stand, by piece ([`SPOTS`]).
pub type OverlayPlaces = std::collections::BTreeMap<String, OverlayPlace>;

/// The pieces, where each stands on the game's picture and how large it gets,
/// in px of a 2560x1440 picture (left, top, width, height), as `spots.ts` has
/// them. Scaled by the picture's height and centred, as the game's HUD is.
const SPOTS: [(&str, [f32; 4]); 6] = [
    ("rock", [2160.0, 470.0, 340.0, 340.0]),
    ("laser", [1682.0, 1004.0, 200.0, 120.0]),
    ("course", [940.0, 1140.0, 680.0, 230.0]),
    ("stops", [636.0, 1140.0, 280.0, 180.0]),
    ("needs", [57.0, 1384.0, 220.0, 44.0]),
    ("warnings", [1280.0, 236.0, 560.0, 104.0]),
];
/// The HUD the mining layer reads: the charge arc and the scan panel (Golem,
/// 2026-10-17).
const MINING_HUD: [f32; 4] = [1520.0, 460.0, 2160.0, 1120.0];
/// The shade reaches so far around a piece.
const SHADE: f32 = 14.0;
const REF_SIZE: (f32, f32) = (2560.0, 1440.0);

/// Where a piece draws (left, top, right, bottom) on a picture `wide` px wide;
/// it stays on it. A wider one reaches out on both sides alike, so its left
/// edge is below 0.
fn spot_area(id: &str, places: &OverlayPlaces, wide: f32) -> [f32; 4] {
    let [x, y, w, h] = SPOTS.iter().find(|s| s.0 == id).map_or([0.0; 4], |s| s.1);
    let place = places.get(id);
    let [x, y] = place.and_then(|p| p.at).unwrap_or([x, y]);
    let scale = place.map(|p| p.size).unwrap_or_default().scale();
    let (w, h) = (w * scale, h * scale);
    let x = if id == "warnings" { x - w / 2.0 } else { x };
    let (left, right) = ((REF_SIZE.0 - wide) / 2.0, (REF_SIZE.0 + wide) / 2.0);
    let x = x.min(right - SHADE - w).max(left + SHADE);
    let y = y.min(REF_SIZE.1 - h).max(SHADE);
    [x - SHADE, y - SHADE, x + w + SHADE, y + h + SHADE]
}

/// What draws now: the pieces that are on, where they stand in the ship the
/// player sits in, and whether the game's mining HUD is read.
struct Drawn {
    pieces: Vec<&'static str>,
    places: OverlayPlaces,
    hud: bool,
}

impl Drawn {
    /// Their areas on a picture `wide` px wide.
    fn areas(&self, wide: f32) -> Vec<[f32; 4]> {
        (self.pieces.iter())
            .map(|id| spot_area(id, &self.places, wide))
            .chain(self.hud.then_some(MINING_HUD))
            .collect()
    }
}

fn drawn(s: &AppSettings, ship: Option<&str>) -> Drawn {
    let mining = s.overlay_layer(crate::overlay_mining::LAYER);
    let warns = s.overlay_layer(crate::no_air::LAYER)
        || (["pull", "brake", "down"].iter()).any(|w| s.flight_warning(w));
    let on = [
        ("rock", mining && s.overlay_mining.rock),
        ("laser", mining && s.overlay_mining.live),
        ("course", s.overlay_layer(crate::overlay_nav::LAYER)),
        ("stops", s.overlay_layer(crate::overlay_stops::LAYER)),
        ("needs", s.overlay_layer(crate::overlay_needs::LAYER)),
        ("warnings", warns),
    ];
    Drawn {
        pieces: (on.iter().filter(|(_, on)| *on).map(|(id, _)| *id)).collect(),
        places: s.places_in(ship),
        hud: mining,
    }
}

/// How wide a picture at `client` is, in px of one 1440 high.
fn wide_of(client: Rect) -> f32 {
    client.width as f32 * REF_SIZE.1 / client.height.max(1) as f32
}

/// A layer's area on a picture at `client`.
fn layer_area([l, t, r, b]: [f32; 4], client: Rect) -> Rect {
    let s = client.height as f32 / REF_SIZE.1;
    let cx = client.x as f32 + client.width as f32 / 2.0;
    let x = |v: f32| (cx + (v - REF_SIZE.0 / 2.0) * s).round() as i32;
    let y = |v: f32| (client.y as f32 + v * s).round() as i32;
    Rect {
        x: x(l),
        y: y(t),
        width: x(r) - x(l),
        height: y(b) - y(t),
    }
}

impl Rect {
    fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.width
            && o.x < self.x + self.width
            && self.y < o.y + o.height
            && o.y < self.y + self.height
    }
}

/// Whether the game stays visible where the layers draw with `front` in
/// the foreground: not minimised, and `front` off the areas of what is `drawn`
/// (the desktop and the taskbar never count).
fn beside(game: isize, front: isize, drawn: &Drawn) -> bool {
    if game == 0 || platform::minimized(game) {
        tracing::info!(game, "overlay hidden: the game is minimised or gone");
        return false;
    }
    if platform::is_shell(front) {
        return true;
    }
    let (client, rect) = (platform::client_rect(game), platform::window_rect(front));
    let up = matches!((client, rect), (Some(client), Some(rect))
        if !drawn.areas(wide_of(client)).iter().any(|a| layer_area(*a, client).overlaps(&rect)));
    if !up {
        let class = platform::class_name(front);
        tracing::info!(?client, front = ?rect, class, "overlay hidden: a window covers the layers");
    }
    up
}

/// A monitor's rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

struct Live {
    target: Target,
    /// The foreground hook (an `HWINEVENTHOOK`), 0 when none. Installed and
    /// removed on the main thread, whose message loop delivers its events.
    hook: isize,
    /// The followed process last seen in the foreground, watched for exit.
    pid: Option<u32>,
    /// Over the target now: shown, or to be shown once the page has loaded.
    wanted: bool,
    /// The monitor to cover.
    rect: Option<Rect>,
    /// The page has loaded: showing it now paints no blank frame.
    loaded: bool,
    /// The followed program's window last seen in the foreground (an
    /// `HWND`), 0 when none: where its picture sits on the overlay.
    window: isize,
    /// Another program's window in the foreground since (0 while the
    /// followed one is), and the hook on its moves (0 when none).
    front: isize,
    moves: isize,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    target: Target::Off,
    hook: 0,
    pid: None,
    wanted: false,
    rect: None,
    loaded: false,
    window: 0,
    front: 0,
    moves: 0,
});

/// For the hook's callback, which gets no context of its own.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// What the overlay is doing, for its layers' workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Showing {
    /// Off: no layer runs.
    Off,
    /// On, but not over its target right now (tabbed out, game closed).
    Waiting,
    /// Over the game.
    Game,
    /// Over a dev build's stand-in ([`OverlayDebugMode`]): layers feed on
    /// recorded frames instead of the game.
    Debug,
}

/// Where the followed window's picture (its client area, what a capture
/// shows) starts on the overlay, in physical px: its client origin less the
/// covered monitor's. `(0, 0)` without one (a debug stand-in shows frames
/// over the whole monitor).
pub(crate) fn picture_offset() -> (i32, i32) {
    let live = LIVE.lock().unwrap();
    let Some(rect) = live.rect else {
        return (0, 0);
    };
    match (&live.target, platform::client_origin(live.window)) {
        (Target::Exe(exe), Some((x, y))) if exe == GAME_EXE => (x - rect.x, y - rect.y),
        _ => (0, 0),
    }
}

/// The program followed right now and where its picture starts on the overlay,
/// for a look at what is behind the glass; `None` for a dev build's overlay
/// over nothing.
pub(crate) fn followed() -> Option<(String, (i32, i32))> {
    let live = LIVE.lock().unwrap();
    let (Target::Exe(exe), Some(rect)) = (&live.target, live.rect) else {
        return None;
    };
    let (x, y) = platform::client_origin(live.window)?;
    Some((exe.clone(), (x - rect.x, y - rect.y)))
}

/// The program a dev build's overlay follows in place of the game.
pub(crate) fn stand_in() -> Option<String> {
    match &LIVE.lock().unwrap().target {
        Target::Exe(exe) if exe != GAME_EXE => Some(exe.clone()),
        _ => None,
    }
}

pub(crate) fn showing() -> Showing {
    let live = LIVE.lock().unwrap();
    match (&live.target, live.wanted) {
        (Target::Off, _) => Showing::Off,
        (_, false) => Showing::Waiting,
        (Target::Exe(exe), true) if exe == GAME_EXE => Showing::Game,
        (_, true) => Showing::Debug,
    }
}

/// Bring the overlay in line with its settings: start or stop following the
/// foreground, open or close the window. Called at startup and from
/// `update_settings`; the work runs on the main thread (the hook needs its
/// message loop, windows are built there).
pub(crate) fn sync(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // Its layers' workers follow the same switches.
    crate::overlay_mining::sync(app);
    crate::overlay_nav::sync(app);
    crate::overlay_needs::sync(app);
    crate::overlay_stops::sync(app);
    crate::overlay_glass::wake(app);
    let app = app.clone();
    // Always queued from another thread: called on the main thread (the
    // synchronous `update_settings` runs there), `run_on_main_thread` runs
    // the closure inline, and building a webview inside a synchronous
    // command deadlocks on Windows.
    tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        if let Err(e) = app.run_on_main_thread(move || sync_main(&handle)) {
            tracing::warn!("overlay sync failed: {e}");
        }
    });
}

fn sync_main(app: &AppHandle) {
    let target = target_of(&app.state::<AppState>().settings.lock().unwrap());
    {
        let mut live = LIVE.lock().unwrap();
        if live.target == target {
            return;
        }
        tracing::debug!(?target, "overlay follows");
        platform::unhook(std::mem::take(&mut live.hook));
        platform::unhook(std::mem::take(&mut live.moves));
        live.front = 0;
        live.window = 0;
        live.target = target.clone();
        live.pid = None;
        live.wanted = false;
        if target == Target::Off {
            live.loaded = false;
        }
    }
    // Off closes it; another target keeps the window (hidden) and its
    // loaded page: a close here is async, and the show below found the
    // dying window, so switching to Always showed nothing (2026-11-28).
    if target == Target::Off {
        close(app);
    } else {
        apply(app, false);
    }
    match target {
        Target::Off => {}
        Target::Always => {
            {
                let mut live = LIVE.lock().unwrap();
                live.wanted = true;
                live.rect = platform::primary_monitor();
            }
            show(app);
        }
        Target::Exe(_) => {
            let hook = platform::hook();
            LIVE.lock().unwrap().hook = hook;
            // The program may be in front already: no change would tell us.
            if let Some(hwnd) = platform::foreground() {
                on_foreground(app, hwnd);
            }
        }
    }
}

/// Whether it stays up beside another window, and what draws.
fn beside_settings(app: &AppHandle) -> (bool, Drawn) {
    let ship = crate::overlay_setup::ship();
    let state = app.state::<AppState>();
    let s = state.settings.lock().unwrap();
    (s.overlay_keep_beside, drawn(&s, ship.as_deref()))
}

/// A window came to the foreground (the hook, on the main thread).
fn on_foreground(app: &AppHandle, hwnd: isize) {
    let (keep_beside, drawn) = beside_settings(app);
    // Never the overlay itself (it can't be activated); should it come
    // through anyway, hiding it here would only flicker it.
    if app
        .get_webview_window(OVERLAY)
        .and_then(|w| native(&w))
        .is_some_and(|h| h == hwnd)
    {
        return;
    }
    let over = {
        let mut live = LIVE.lock().unwrap();
        let Target::Exe(exe) = &live.target else {
            return;
        };
        let pid = platform::window_pid(hwnd);
        let name = pid.and_then(platform::process_file_name);
        let ours = name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(exe));
        tracing::trace!(?pid, ?name, ours, "foreground changed");
        match pid.filter(|_| ours) {
            Some(pid) => {
                live.wanted = true;
                live.window = hwnd;
                live.rect = platform::monitor_of(hwnd).or(live.rect);
                live.front = 0;
                platform::unhook(std::mem::take(&mut live.moves));
                if live.pid != Some(pid) {
                    live.pid = Some(pid);
                    watch_exit(app, pid);
                }
                true
            }
            // Passing through Windows' switcher: nothing changes until a
            // real window is in front.
            None if platform::is_switcher(hwnd) => return,
            None => {
                // Another window in front: up while the game stays visible
                // where the layers draw, checked again as it moves.
                let game = if live.pid.is_some() { live.window } else { 0 };
                live.wanted = keep_beside && beside(game, hwnd, &drawn);
                live.front = hwnd;
                platform::unhook(std::mem::take(&mut live.moves));
                if game != 0
                    && let Some(pid) = pid
                {
                    live.moves = platform::hook_moves(pid);
                }
                live.wanted
            }
        }
    };
    apply(app, over);
}

/// The front window (not the game) moved or resized (the moves hook, on
/// the main thread).
// Only the Win32 moves hook calls this; the other platforms just build.
#[cfg_attr(not(windows), allow(dead_code))]
fn on_moved(app: &AppHandle, hwnd: isize) {
    let over = {
        let mut live = LIVE.lock().unwrap();
        if live.front == 0 || live.front != hwnd {
            return;
        }
        let (keep_beside, drawn) = beside_settings(app);
        let up = keep_beside && live.pid.is_some() && beside(live.window, hwnd, &drawn);
        if up == live.wanted {
            return;
        }
        live.wanted = up;
        up
    };
    tracing::trace!(over, "front window moved");
    apply(app, over);
}

fn apply(app: &AppHandle, over: bool) {
    if over {
        show(app);
        crate::overlay_glass::wake(app);
    } else if let Some(w) = app.get_webview_window(OVERLAY)
        && let Some(hwnd) = native(&w)
    {
        // Win32 both ways: Tauri tracks its own visible flag, which a quiet
        // show bypasses, so its `hide` would think there is nothing to do.
        platform::hide(hwnd);
    }
}

/// Close the overlay once the followed process ends.
fn watch_exit(app: &AppHandle, pid: u32) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("overlay-game-exit".into())
        .spawn(move || {
            if !platform::wait_for_exit(pid) {
                return;
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                {
                    let mut live = LIVE.lock().unwrap();
                    if live.pid != Some(pid) {
                        return;
                    }
                    live.pid = None;
                    live.wanted = false;
                    live.loaded = false;
                    live.window = 0;
                    live.front = 0;
                    platform::unhook(std::mem::take(&mut live.moves));
                }
                tracing::debug!(pid, "followed program ended: closing the overlay");
                close(&handle);
            });
        });
    if let Err(e) = spawned {
        tracing::warn!("overlay: no exit watcher: {e}");
    }
}

/// Show the overlay over its monitor, building it first if it is closed.
fn show(app: &AppHandle) {
    let (rect, loaded) = {
        let live = LIVE.lock().unwrap();
        (live.rect, live.loaded)
    };
    let window = match app.get_webview_window(OVERLAY) {
        Some(w) => w,
        None => match build(app) {
            Ok(w) => w,
            Err(e) => {
                tracing::warn!("building the overlay failed: {e}");
                return;
            }
        },
    };
    if let Some(r) = rect {
        let _ = window.set_position(PhysicalPosition::new(r.x, r.y));
        let _ = window.set_size(PhysicalSize::new(
            r.width.max(1) as u32,
            (r.height - 1).max(1) as u32,
        ));
    }
    if loaded {
        show_quietly(&window);
    }
}

/// The window's native handle, where the platform has the one the overlay
/// works with (Win32). Elsewhere none: the overlay is a Windows feature, and
/// the other platforms only have to build.
#[cfg(windows)]
fn native<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> Option<isize> {
    window.hwnd().ok().map(|h| h.0 as isize)
}

#[cfg(not(windows))]
fn native<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>) -> Option<isize> {
    None
}

/// Show without activating: Tauri's `show` activates the window, which takes
/// the foreground from the game (and the hook would then hide it again).
fn show_quietly(window: &tauri::WebviewWindow) {
    match native(window) {
        Some(hwnd) => platform::show_no_activate(hwnd),
        None => {
            let _ = window.show();
        }
    }
}

fn build(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("hud".into()))
        .title("Starlume overlay")
        .visible(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .on_page_load(|window, payload| {
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            let wanted = {
                let mut live = LIVE.lock().unwrap();
                live.loaded = true;
                live.wanted
            };
            tracing::debug!(wanted, "overlay page loaded");
            if wanted && let Some(w) = window.app_handle().get_webview_window(OVERLAY) {
                show_quietly(&w);
            }
        })
        .build()?;
    let _ = window.set_ignore_cursor_events(true);
    if let Some(hwnd) = native(&window) {
        platform::plain_window(hwnd);
    }
    Ok(window)
}

fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(OVERLAY) {
        let _ = w.destroy();
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, RECT, WAIT_OBJECT_0};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_EXTENDED_FRAME_BOUNDS,
        DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmGetWindowAttribute, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
    };
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GetClassNameW,
        GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
        GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindow, OBJID_WINDOW, SW_HIDE,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, WINEVENT_OUTOFCONTEXT, WS_EX_NOACTIVATE,
    };

    use super::Rect;

    /// Follow foreground changes. Out of context: the events come through
    /// this (main) thread's message loop, no DLL goes into other processes.
    /// Own-process changes are included: tabbing to Starlume hides it too.
    pub fn hook() -> isize {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if hook.is_null() {
            tracing::warn!("overlay: the foreground hook could not be installed");
        }
        hook as isize
    }

    /// Follow one process's window moves and resizes (the front window's,
    /// while it isn't the game). Scoped to that process: a system-wide
    /// location hook would wake for every caret and cursor.
    pub fn hook_moves(pid: u32) -> isize {
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                std::ptr::null_mut(),
                Some(on_event),
                pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        hook as isize
    }

    pub fn unhook(hook: isize) {
        if hook != 0 {
            unsafe { UnhookWinEvent(hook as HWINEVENTHOOK) };
        }
    }

    unsafe extern "system" fn on_event(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        _id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if id_object != OBJID_WINDOW || hwnd.is_null() {
            return;
        }
        if let Some(app) = super::APP.get() {
            if event == EVENT_OBJECT_LOCATIONCHANGE {
                super::on_moved(app, hwnd as isize);
            } else {
                super::on_foreground(app, hwnd as isize);
            }
        }
    }

    /// Minimised, or gone.
    pub fn minimized(hwnd: isize) -> bool {
        unsafe { IsWindow(hwnd as HWND) == 0 || IsIconic(hwnd as HWND) != 0 }
    }

    /// The desktop or a taskbar: in front, it covers nothing.
    pub fn class_name(hwnd: isize) -> String {
        let mut buf = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd as HWND, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    pub fn is_shell(hwnd: isize) -> bool {
        matches!(
            class_name(hwnd).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }

    /// Windows' own switching windows: the Alt+Tab view (Windows 11's
    /// covers the monitor's work area and takes the foreground even on a
    /// quick tab, 2026-11-28), Task View, and the staging window a
    /// foreground change passes through.
    pub fn is_switcher(hwnd: isize) -> bool {
        matches!(
            class_name(hwnd).as_str(),
            "XamlExplorerHostIslandWindow"
                | "MultitaskingViewFrame"
                | "TaskSwitcherWnd"
                | "ForegroundStaging"
        )
    }

    fn rect_of(r: RECT) -> Rect {
        Rect {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        }
    }

    /// The window as drawn on screen (without Windows 10/11's invisible
    /// resize borders).
    pub fn window_rect(hwnd: isize) -> Option<Rect> {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        let drawn = unsafe {
            DwmGetWindowAttribute(
                hwnd as HWND,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&raw mut r).cast(),
                size_of::<RECT>() as u32,
            )
        } == 0;
        if drawn || unsafe { GetWindowRect(hwnd as HWND, &mut r) } != 0 {
            return Some(rect_of(r));
        }
        None
    }

    /// The window's client area (its picture) on the screen.
    pub fn client_rect(hwnd: isize) -> Option<Rect> {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        if unsafe { GetClientRect(hwnd as HWND, &mut r) } == 0 {
            return None;
        }
        let (x, y) = client_origin(hwnd)?;
        Some(Rect {
            x,
            y,
            width: r.right - r.left,
            height: r.bottom - r.top,
        })
    }

    pub fn foreground() -> Option<isize> {
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.is_null()).then_some(hwnd as isize)
    }

    pub fn window_pid(hwnd: isize) -> Option<u32> {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd as HWND, &mut pid) };
        (pid != 0).then_some(pid)
    }

    /// The program's file name (`StarCitizen.exe`), without its folder.
    pub fn process_file_name(pid: u32) -> Option<String> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok =
                QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
            CloseHandle(process);
            if ok == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            path.rsplit(['\\', '/']).next().map(str::to_string)
        }
    }

    /// Block until the process ends. False when it can't be waited on.
    pub fn wait_for_exit(pid: u32) -> bool {
        unsafe {
            let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if process.is_null() {
                return false;
            }
            let ended = WaitForSingleObject(process, INFINITE) == WAIT_OBJECT_0;
            CloseHandle(process);
            ended
        }
    }

    fn monitor_rect(monitor: HMONITOR) -> Option<Rect> {
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return None;
        }
        let r = info.rcMonitor;
        Some(Rect {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        })
    }

    pub fn monitor_of(hwnd: isize) -> Option<Rect> {
        monitor_rect(unsafe { MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST) })
    }

    /// The window's client area origin on the screen.
    pub fn client_origin(hwnd: isize) -> Option<(i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut p = POINT { x: 0, y: 0 };
        (unsafe { ClientToScreen(hwnd as HWND, &mut p) } != 0).then_some((p.x, p.y))
    }

    pub fn primary_monitor() -> Option<Rect> {
        monitor_rect(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) })
    }

    /// Show it on top without activating it.
    pub fn show_no_activate(hwnd: isize) {
        let hwnd = hwnd as HWND;
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }

    pub fn hide(hwnd: isize) {
        unsafe { ShowWindow(hwnd as HWND, SW_HIDE) };
    }

    /// Never activated (clicks pass through anyway). Windows 11 draws a 1 px
    /// accent border, rounds the corners and zooms every top-level window in
    /// on show, borderless ones included: all off.
    pub fn plain_window(hwnd: isize) {
        let hwnd = hwnd as HWND;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
        }
        let none: u32 = DWMWA_COLOR_NONE;
        let square: i32 = DWMWCP_DONOTROUND;
        let still: i32 = 1;
        let set = |attribute: i32, value: *const c_void| unsafe {
            DwmSetWindowAttribute(hwnd, attribute as u32, value, 4);
        };
        set(DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const still).cast());
        set(DWMWA_BORDER_COLOR, (&raw const none).cast());
        set(DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const square).cast());
    }
}

#[cfg(not(windows))]
mod platform {
    //! The overlay is Windows-only, like the game.
    use super::Rect;
    pub fn hook() -> isize {
        0
    }
    pub fn unhook(_: isize) {}
    pub fn hook_moves(_: u32) -> isize {
        0
    }
    pub fn minimized(_: isize) -> bool {
        true
    }
    pub fn is_shell(_: isize) -> bool {
        false
    }
    pub fn is_switcher(_: isize) -> bool {
        false
    }
    pub fn class_name(_: isize) -> String {
        String::new()
    }
    pub fn window_rect(_: isize) -> Option<Rect> {
        None
    }
    pub fn client_rect(_: isize) -> Option<Rect> {
        None
    }
    pub fn foreground() -> Option<isize> {
        None
    }
    pub fn window_pid(_: isize) -> Option<u32> {
        None
    }
    pub fn process_file_name(_: u32) -> Option<String> {
        None
    }
    pub fn wait_for_exit(_: u32) -> bool {
        false
    }
    pub fn monitor_of(_: isize) -> Option<Rect> {
        None
    }
    pub fn primary_monitor() -> Option<Rect> {
        None
    }
    pub fn client_origin(_: isize) -> Option<(i32, i32)> {
        None
    }
    pub fn plain_window(_: isize) {}
    pub fn show_no_activate(_: isize) {}
    pub fn hide(_: isize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_unless_enabled() {
        let mut s = AppSettings::default();
        assert!(!s.overlay_enabled);
        s.overlay_debug.mode = OverlayDebugMode::Always;
        assert_eq!(target_of(&s), Target::Off);
    }

    #[test]
    fn follows_the_game_by_default() {
        let s = AppSettings {
            overlay_enabled: true,
            ..Default::default()
        };
        assert_eq!(target_of(&s), Target::Exe(GAME_EXE.into()));
    }

    #[test]
    fn debug_mode_only_in_dev_builds() {
        let mut s = AppSettings {
            overlay_enabled: true,
            ..Default::default()
        };
        s.overlay_debug.mode = OverlayDebugMode::Follow;
        let expected = if cfg!(debug_assertions) {
            Target::Exe("notepad.exe".into())
        } else {
            Target::Exe(GAME_EXE.into())
        };
        assert_eq!(target_of(&s), expected);
    }

    #[test]
    fn the_layer_area_follows_the_picture() {
        let mining = [1520.0, 460.0, 2510.0, 1120.0];
        let at_ref = layer_area(
            mining,
            Rect {
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
            },
        );
        assert_eq!(
            at_ref,
            Rect {
                x: 1520,
                y: 460,
                width: 990,
                height: 660
            }
        );
        // An ultrawide picture on a second screen: the HUD stays centred.
        let wide = layer_area(
            mining,
            Rect {
                x: 2560,
                y: 0,
                width: 3440,
                height: 1440,
            },
        );
        assert_eq!((wide.x, wide.y, wide.width), (2560 + 440 + 1520, 460, 990));
        // A window beside the area doesn't cover it; one over it does.
        let left = Rect {
            x: 0,
            y: 0,
            width: 1500,
            height: 1440,
        };
        assert!(!at_ref.overlaps(&left));
        let over = Rect {
            x: 1400,
            y: 300,
            width: 400,
            height: 400,
        };
        assert!(at_ref.overlaps(&over));
    }

    fn with(layers: &[&str]) -> AppSettings {
        AppSettings {
            overlay_enabled: true,
            overlay_layers: layers.iter().map(|l| l.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn only_what_is_on_has_to_stay_free() {
        // The two mining pieces and the HUD they read.
        let areas = |s: &AppSettings| drawn(s, None).areas(REF_SIZE.0);
        assert_eq!(areas(&with(&["mining"])).len(), 3);
        let mut s = with(&["mining"]);
        s.overlay_mining.live = false;
        assert_eq!(areas(&s).len(), 2);
        // The course brings its warnings, which share one place.
        assert_eq!(areas(&with(&["nav"])).len(), 2);
        assert_eq!(areas(&with(&["nav", "air"])).len(), 2);
        assert!(areas(&with(&[])).is_empty());
    }

    #[test]
    fn a_moved_piece_keeps_its_new_place_free_and_stays_on_the_screen() {
        let mut places = OverlayPlaces::new();
        let spot_area = |id: &str, p: &OverlayPlaces| super::spot_area(id, p, REF_SIZE.0);
        assert_eq!(spot_area("rock", &places), [2146.0, 456.0, 2514.0, 824.0]);
        let mut put = |id: &str, at, size| {
            places.insert(id.to_string(), OverlayPlace { at, size });
            spot_area(id, &places)
        };
        let moved = put("rock", Some([100.0, 200.0]), OverlaySize::Normal);
        assert_eq!(moved, [86.0, 186.0, 454.0, 554.0]);
        // Larger at the edge it moves in.
        let large = put("rock", Some([2300.0, 200.0]), OverlaySize::Large);
        assert_eq!(large[2], 2560.0);
        // The warnings are placed by their middle.
        let warns = put("warnings", None, OverlaySize::Normal);
        assert_eq!((warns[0] + warns[2]) / 2.0, 1280.0);
    }

    #[test]
    fn on_a_wide_screen_a_piece_reaches_the_outer_monitors() {
        // Three monitors as one, 5760x1080.
        let client = Rect {
            x: 0,
            y: 0,
            width: 5760,
            height: 1080,
        };
        let wide = wide_of(client);
        assert_eq!(wide, 7680.0);
        let put = |x: f32| {
            let place = OverlayPlace {
                at: Some([x, 200.0]),
                size: OverlaySize::Normal,
            };
            let area = spot_area("rock", &OverlayPlaces::from([("rock".into(), place)]), wide);
            layer_area(area, client)
        };
        // At both outer edges it stays on the picture.
        assert_eq!(put(-9000.0).x, 0);
        assert_eq!(put(9000.0).x + put(9000.0).width, 5760);
        // Where nobody moved it, it stands off the middle as ever.
        let own = layer_area(spot_area("rock", &OverlayPlaces::new(), wide), client);
        assert_eq!(
            own.x,
            (2880.0 + (2146.0 - 1280.0) * 0.75_f32).round() as i32
        );
    }

    #[test]
    fn a_ship_has_its_own_places_and_the_base_ones_for_the_rest() {
        let at = |x: f32| OverlayPlace {
            at: Some([x, 200.0]),
            size: OverlaySize::Normal,
        };
        let mut s = with(&["mining"]);
        s.overlay_places = [("rock".into(), at(100.0)), ("laser".into(), at(200.0))].into();
        let golem = OverlayPlaces::from([("rock".into(), at(300.0))]);
        s.overlay_ships = [("DRAK_Golem".into(), golem)].into();
        let x = |ship: Option<&str>, id: &str| drawn(&s, ship).places[id].at.unwrap()[0];
        assert_eq!((x(None, "rock"), x(None, "laser")), (100.0, 200.0));
        let golem = Some("DRAK_Golem");
        assert_eq!((x(golem, "rock"), x(golem, "laser")), (300.0, 200.0));
        assert_eq!(x(Some("ARGO_MOLE"), "rock"), 100.0);
    }

    #[test]
    fn the_flight_warnings_go_with_the_course_until_they_are_picked() {
        let on = |s: &AppSettings| ["pull", "brake", "down"].map(|w| s.flight_warning(w));
        assert_eq!(on(&with(&["mining"])), [false; 3]);
        let mut s = with(&["nav"]);
        assert_eq!(on(&s), [true; 3]);
        // Left off the plate before, it does not come back as a sign.
        s.overlay_nav.hidden = vec!["brake".into()];
        assert_eq!(on(&s), [true, false, true]);
        s.overlay_warnings = Some(vec!["brake".into()]);
        assert_eq!(on(&s), [false, true, false]);
        s.overlay_layers.clear();
        assert_eq!(on(&s), [false, true, false]);
        s.overlay_enabled = false;
        assert_eq!(on(&s), [false; 3]);
    }

    #[test]
    fn old_settings_have_the_overlay_off() {
        let old: AppSettings = serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert!(!old.overlay_enabled);
        assert_eq!(old.overlay_debug, OverlayDebug::default());
    }
}
