//! How bright the game is behind each piece of the overlay, so that the shade
//! under its text darkens over a bright sky and stays light over space.
//!
//! The overlay's page says where its pieces stand ([`overlay_glass_watch`]);
//! those spots, and nothing else, are looked at in a capture of the game's own
//! window, so the overlay never sees itself. No picture is kept.
//!
//! **Gate.** The overlay's switch and its own (`overlay_dark`). Local reads
//! only, no network.
//!
//! **Cost.** Four looks a second at a few hundred px a side, and only while
//! something is drawn over the game. Nothing drawn, or the overlay hidden,
//! ends the thread and its capture; a piece that comes up or the overlay
//! shown again ([`wake`]) starts them anew.

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use svc_capture::{Frame, Rect, Session};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::overlay::{Showing, showing};

const EVENT: &str = "overlay:glass";
const EVERY: Duration = Duration::from_millis(250);
/// After a look that gave no picture (the game's window changes its size).
const AGAIN: Duration = Duration::from_secs(2);
/// About so many pixels of a spot are looked at.
const PIXELS: u32 = 2_000;
/// So much of a spot is darker than what counts as its brightness: a few
/// bright lines of the game's HUD do not make a spot bright.
const DARKER: f32 = 0.8;
/// How far it follows a change at one look: at once into the light, slowly
/// back, so that nothing flickers.
const UP: f32 = 0.7;
const DOWN: f32 = 0.25;
/// A change smaller than this is not told.
const TELL: f32 = 0.03;

/// Where a piece of the overlay stands, in physical px of its window.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
pub struct GlassSpot {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// How bright the game is behind a piece, 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct GlassLight {
    pub id: String,
    pub light: f32,
}

#[derive(Default)]
struct State {
    spots: Vec<GlassSpot>,
    looking: bool,
    /// As it follows the picture, and as it was told last.
    now: Vec<GlassLight>,
    shown: Vec<GlassLight>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The overlay's page: its pieces stand here now (none: nothing is drawn).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_glass_watch(app: AppHandle, spots: Vec<GlassSpot>) {
    {
        let mut state = state();
        let stands = |l: &GlassLight| spots.iter().any(|s| s.id == l.id);
        state.now.retain(stands);
        state.shown.retain(stands);
        state.spots = spots;
    }
    wake(&app);
}

/// The brightness as it is now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_glass_state() -> Vec<GlassLight> {
    state().shown.clone()
}

/// Whether there is anything to look at.
fn wanted(app: &AppHandle) -> bool {
    let on = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        s.overlay_enabled && s.overlay_dark
    };
    on && matches!(showing(), Showing::Game | Showing::Debug)
}

/// Look, if there is something to look at and nobody does yet. Called when a
/// piece comes up, the overlay is shown and a switch changes.
pub(crate) fn wake(app: &AppHandle) {
    if !wanted(app) {
        return;
    }
    {
        let mut state = state();
        if state.looking || state.spots.is_empty() {
            return;
        }
        state.looking = true;
    }
    let of = app.clone();
    let spawned = std::thread::Builder::new()
        .name("overlay-glass".into())
        .spawn(move || run(&of));
    if let Err(e) = spawned {
        tracing::warn!("overlay: nobody looks at the glass: {e}");
        state().looking = false;
    }
}

fn run(app: &AppHandle) {
    let mut session: Option<Session> = None;
    loop {
        let on = wanted(app);
        let spots = {
            let mut state = state();
            if !on || state.spots.is_empty() {
                state.looking = false;
                return;
            }
            state.spots.clone()
        };
        let Some((exe, offset)) = crate::overlay::followed() else {
            // A dev build's overlay over nothing: it has no picture.
            state().looking = false;
            return;
        };
        if session.is_none() {
            session = Session::open_exe(&exe)
                .inspect_err(|e| tracing::debug!("overlay: no picture behind the glass: {e}"))
                .ok();
        }
        let seen = session.as_mut().and_then(|s| look(s, &spots, offset));
        let Some(seen) = seen else {
            session = None;
            std::thread::sleep(AGAIN);
            continue;
        };
        let told = {
            let mut state = state();
            state.now = follow(&state.now, seen);
            // Against what was told: a slow change is told in the end.
            changed(&state.shown, &state.now).then(|| {
                state.shown = state.now.clone();
                state.shown.clone()
            })
        };
        if let Some(lights) = told {
            let _ = app.emit(EVENT, lights);
        }
        std::thread::sleep(EVERY);
    }
}

/// The brightness of every spot that is on the picture.
fn look(session: &mut Session, spots: &[GlassSpot], offset: (i32, i32)) -> Option<Vec<GlassLight>> {
    let mut seen = Vec::with_capacity(spots.len());
    for spot in spots {
        let Some(rect) = on_picture(spot, offset) else {
            continue;
        };
        let (_, part) = session.region(rect).ok()?;
        if let Some(light) = brightness(&part) {
            seen.push(GlassLight {
                id: spot.id.clone(),
                light,
            });
        }
    }
    Some(seen)
}

/// A spot of the overlay's window on the game's picture, which starts at
/// `offset` there.
fn on_picture(spot: &GlassSpot, (x, y): (i32, i32)) -> Option<Rect> {
    let (left, top) = (spot.x - f64::from(x), spot.y - f64::from(y));
    let (right, bottom) = (left + spot.w, top + spot.h);
    let (l, t) = (left.max(0.0) as u32, top.max(0.0) as u32);
    let (r, b) = (right.max(0.0) as u32, bottom.max(0.0) as u32);
    (r > l && b > t).then_some(Rect {
        x: l,
        y: t,
        w: r - l,
        h: b - t,
    })
}

/// As bright as [`DARKER`] of the picture is not, 0 to 1; `None` for an empty
/// one.
fn brightness(part: &Frame) -> Option<f32> {
    let pixels = part.width() * part.height();
    if pixels == 0 {
        return None;
    }
    // An odd step, so that it does not run down one column.
    let step = (pixels / PIXELS).max(1) | 1;
    let mut counts = [0u32; 256];
    let mut all = 0;
    for px in part.pixels().step_by(step as usize) {
        let [r, g, b, _] = px.0.map(u32::from);
        counts[((r * 54 + g * 183 + b * 19) >> 8) as usize] += 1;
        all += 1;
    }
    let mut left = (all as f32 * DARKER) as u32;
    let at = counts.iter().position(|n| {
        let here = left < *n;
        left = left.saturating_sub(*n);
        here
    })?;
    Some(at as f32 / 255.0)
}

fn follow(was: &[GlassLight], seen: Vec<GlassLight>) -> Vec<GlassLight> {
    let eased = |now: GlassLight| {
        let before = was.iter().find(|w| w.id == now.id).map(|w| w.light);
        let light = before.map_or(now.light, |b| {
            let part = if now.light > b { UP } else { DOWN };
            b + (now.light - b) * part
        });
        GlassLight { light, ..now }
    };
    seen.into_iter().map(eased).collect()
}

/// Whether anyone would see the difference.
fn changed(was: &[GlassLight], now: &[GlassLight]) -> bool {
    was.len() != now.len()
        || now.iter().any(|n| {
            (was.iter().find(|w| w.id == n.id)).is_none_or(|w| (w.light - n.light).abs() >= TELL)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32, of: impl Fn(u32, u32) -> u8) -> Frame {
        let at = |n: u32| of(n % w, n / w);
        let rgba = (0..w * h).flat_map(|n| [at(n), at(n), at(n), 255]);
        Frame::from_rgba(w, h, rgba.collect()).unwrap()
    }

    fn light(id: &str, light: f32) -> GlassLight {
        GlassLight {
            id: id.into(),
            light,
        }
    }

    #[test]
    fn a_bright_sky_is_bright_and_a_few_hud_lines_are_not() {
        let near = |v: Option<f32>, to: f32| (v.unwrap() - to).abs() < 0.01;
        assert!(near(brightness(&picture(400, 200, |_, _| 255)), 1.0));
        assert!(near(brightness(&picture(400, 200, |_, _| 0)), 0.0));
        // Space with a line of text every tenth row.
        let hud = picture(400, 200, |_, y| if y % 10 == 0 { 255 } else { 20 });
        assert!(near(brightness(&hud), 20.0 / 255.0));
        // Half of it a white planet: the text on that half has to be read.
        let half = picture(400, 200, |x, _| if x < 200 { 240 } else { 10 });
        assert!(near(brightness(&half), 240.0 / 255.0));
        assert_eq!(brightness(&picture(0, 0, |_, _| 0)), None);
        assert!(near(brightness(&picture(1, 1, |_, _| 51)), 0.2));
    }

    #[test]
    fn a_spot_is_cut_to_the_picture() {
        let spot = |x: f64, y: f64| GlassSpot {
            id: "rock".into(),
            x,
            y,
            w: 100.0,
            h: 50.0,
        };
        let at = |r: Option<Rect>| r.map(|r| (r.x, r.y, r.w, r.h));
        assert_eq!(
            at(on_picture(&spot(300.0, 200.0), (100, 30))),
            Some((200, 170, 100, 50))
        );
        // Half beside a windowed game, and all of it.
        assert_eq!(
            at(on_picture(&spot(60.0, 200.0), (100, 0))),
            Some((0, 200, 60, 50))
        );
        assert_eq!(at(on_picture(&spot(-20.0, 200.0), (100, 0))), None);
    }

    #[test]
    fn it_darkens_at_once_and_lightens_slowly() {
        let of = |was: f32, now: f32| follow(&[light("a", was)], vec![light("a", now)])[0].light;
        assert!(of(0.1, 0.9) > 0.6);
        assert!(of(0.9, 0.1) > 0.6);
        // One that comes up starts where it is.
        assert_eq!(follow(&[], vec![light("a", 0.9)])[0].light, 0.9);
    }

    #[test]
    fn it_tells_only_what_one_sees() {
        let was = [light("a", 0.5)];
        assert!(!changed(&was, &[light("a", 0.52)]));
        assert!(changed(&was, &[light("a", 0.6)]));
        assert!(changed(&was, &[light("a", 0.5), light("b", 0.1)]));
        assert!(changed(&was, &[]));
    }

    #[test]
    fn it_is_on_for_everyone() {
        let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
        assert!(old.overlay_dark);
    }
}
