//! The overlay over the game (decision 01a20c94): one transparent,
//! click-through, always-on-top webview window that layers draw into.
//!
//! **When it shows.** Only while Star Citizen's window is the foreground
//! window. A WinEvent hook on foreground changes (no poll, nothing runs while
//! the foreground stays put) shows it over the game's monitor and hides it
//! when you tab out. When the game's process ends the window closes, not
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
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    target: Target::Off,
    hook: 0,
    pid: None,
    wanted: false,
    rect: None,
    loaded: false,
    window: 0,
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
        live.target = target.clone();
        live.pid = None;
        live.wanted = false;
        live.loaded = false;
    }
    close(app);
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

/// A window came to the foreground (the hook, on the main thread).
fn on_foreground(app: &AppHandle, hwnd: isize) {
    // Never the overlay itself (it can't be activated); should it come
    // through anyway, hiding it here would only flicker it.
    if app
        .get_webview_window(OVERLAY)
        .and_then(|w| w.hwnd().ok())
        .is_some_and(|h| h.0 as isize == hwnd)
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
                if live.pid != Some(pid) {
                    live.pid = Some(pid);
                    watch_exit(app, pid);
                }
                true
            }
            None => {
                live.wanted = false;
                false
            }
        }
    };
    if over {
        show(app);
    } else if let Some(w) = app.get_webview_window(OVERLAY)
        && let Ok(hwnd) = w.hwnd()
    {
        // Win32 both ways: Tauri tracks its own visible flag, which a quiet
        // show bypasses, so its `hide` would think there is nothing to do.
        platform::hide(hwnd.0 as isize);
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

/// Show without activating: Tauri's `show` activates the window, which takes
/// the foreground from the game (and the hook would then hide it again).
fn show_quietly(window: &tauri::WebviewWindow) {
    match window.hwnd() {
        Ok(hwnd) => platform::show_no_activate(hwnd.0 as isize),
        Err(_) => {
            let _ = window.show();
        }
    }
}

fn build(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, OVERLAY, WebviewUrl::App("overlay".into()))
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
    if let Ok(hwnd) = window.hwnd() {
        platform::plain_window(hwnd.0 as isize);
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

    use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, WAIT_OBJECT_0};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_TRANSITIONS_FORCEDISABLED,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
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
        EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowThreadProcessId, HWND_TOPMOST, OBJID_WINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        WINEVENT_OUTOFCONTEXT, WS_EX_NOACTIVATE,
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

    pub fn unhook(hook: isize) {
        if hook != 0 {
            unsafe { UnhookWinEvent(hook as HWINEVENTHOOK) };
        }
    }

    unsafe extern "system" fn on_event(
        _hook: HWINEVENTHOOK,
        _event: u32,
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
            super::on_foreground(app, hwnd as isize);
        }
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
    fn old_settings_have_the_overlay_off() {
        let old: AppSettings = serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert!(!old.overlay_enabled);
        assert_eq!(old.overlay_debug, OverlayDebug::default());
    }
}
