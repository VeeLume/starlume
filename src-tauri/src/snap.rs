//! Windows 11's layout menu on our own maximize button.
//!
//! The app draws its title bar itself (`decorations: false`), and the page
//! drags it with `app-region`, which leaves moving, double-clicking and
//! snapping to an edge to Windows. One thing Windows only does over a button
//! it knows: the menu of window layouts that opens over the maximize button.
//! It asks the window under the pointer, and that is the webview's, which
//! never says "maximize button". So a transparent child window lies over the
//! page's button and says it. Windows Terminal does the same for its tabs.
//!
//! The page no longer sees the pointer there: the child window maximizes and
//! restores itself, and tells the page when to light the button.

use serde::Deserialize;
use specta::Type;
use tauri::WebviewWindow;

/// The page's maximize button, in physical pixels of the window's inside.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows has the button"))]
pub struct ButtonPlace {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Lay the native button where the page drew its own, or take it away.
#[tauri::command]
#[specta::specta]
pub fn place_maximize_button(window: WebviewWindow, place: Option<ButtonPlace>) {
    if window.label() != crate::window::MAIN {
        return;
    }
    let on_main = window.clone();
    let _ = window.run_on_main_thread(move || {
        #[cfg(windows)]
        native::place(&on_main, place);
        #[cfg(not(windows))]
        let _ = (on_main, place);
    });
}

#[cfg(windows)]
mod native {
    use std::ptr::{null, null_mut};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GA_ROOT, GetAncestor, HTMAXBUTTON,
        HWND_TOP, IsWindow, IsZoomed, PostMessageW, RegisterClassW, SC_MAXIMIZE, SC_RESTORE,
        SM_CYFRAME, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
        WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SYSCOMMAND,
        WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_NOREDIRECTIONBITMAP,
    };
    use windows_sys::w;

    use super::ButtonPlace;

    /// Whether the pointer is on the button, for the page to light its own.
    const LIT_EVENT: &str = "maximize-lit";

    /// The button's window, or 0. The main window takes it along when it closes.
    static BUTTON: AtomicIsize = AtomicIsize::new(0);
    static LIT: AtomicBool = AtomicBool::new(false);
    static PRESSED: AtomicBool = AtomicBool::new(false);
    static APP: OnceLock<AppHandle> = OnceLock::new();

    pub fn place(window: &WebviewWindow, place: Option<ButtonPlace>) {
        let _ = APP.set(window.app_handle().clone());
        let Ok(parent) = window.hwnd() else { return };
        let parent = parent.0 as HWND;
        let mut button = BUTTON.load(Ordering::SeqCst) as HWND;
        // SAFETY: plain window calls on the thread that owns both windows.
        unsafe {
            if !button.is_null() && IsWindow(button) == 0 {
                button = null_mut();
            }
            let Some(place) = place else {
                if !button.is_null() {
                    DestroyWindow(button);
                }
                BUTTON.store(0, Ordering::SeqCst);
                light(false);
                return;
            };
            if button.is_null() {
                button = create(parent);
                if button.is_null() {
                    tracing::warn!("no layout menu on the maximize button: no window for it");
                    return;
                }
                BUTTON.store(button as isize, Ordering::SeqCst);
            }
            // The window's upper edge stays free: Tauri's own child window
            // resizes there, on a strip of this height.
            let edge = if IsZoomed(parent) != 0 {
                0
            } else {
                GetSystemMetricsForDpi(SM_CYFRAME, GetDpiForWindow(parent))
            };
            let top = place.y.max(edge);
            SetWindowPos(
                button,
                HWND_TOP,
                place.x,
                top,
                place.width,
                (place.y + place.height - top).max(0),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    /// SAFETY: on the thread of `parent`, which must be a window.
    unsafe fn create(parent: HWND) -> HWND {
        static CLASS: OnceLock<()> = OnceLock::new();
        let class = w!("STARLUME_MAXIMIZE_BUTTON");
        unsafe {
            let instance = GetModuleHandleW(null());
            CLASS.get_or_init(|| {
                RegisterClassW(&WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: instance,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: null_mut(),
                    lpszMenuName: null(),
                    lpszClassName: class,
                });
            });
            // No surface to draw on, so nothing of it shows. Not a layered window:
            // Windows refuses those as children of an app without a compatibility
            // manifest, which Tauri's has not.
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                class,
                null(),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                parent,
                null_mut(),
                instance,
                null(),
            )
        }
    }

    fn light(on: bool) {
        if LIT.swap(on, Ordering::SeqCst) != on
            && let Some(app) = APP.get()
        {
            let _ = app.emit_to(crate::window::MAIN, LIT_EVENT, on);
        }
    }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_NCHITTEST => HTMAXBUTTON as LRESULT,
            WM_NCMOUSEMOVE => {
                if !LIT.load(Ordering::SeqCst) {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    // SAFETY: a whole struct for a live window.
                    unsafe { TrackMouseEvent(&mut track) };
                    light(true);
                }
                // The default answer keeps the menu's own timer.
                unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                PRESSED.store(false, Ordering::SeqCst);
                light(false);
                0
            }
            // Not the default: it would wait for the button to come up by itself.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                PRESSED.store(true, Ordering::SeqCst);
                0
            }
            WM_NCLBUTTONUP => {
                if PRESSED.swap(false, Ordering::SeqCst) {
                    // SAFETY: the parent outlives its child.
                    unsafe {
                        let window = GetAncestor(hwnd, GA_ROOT);
                        let to = if IsZoomed(window) != 0 {
                            SC_RESTORE
                        } else {
                            SC_MAXIMIZE
                        };
                        PostMessageW(window, WM_SYSCOMMAND, to as WPARAM, 0);
                    }
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }
}
