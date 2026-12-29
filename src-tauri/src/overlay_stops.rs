//! The overlay's layer of stopping distances: how far the ship flies until it
//! stands, for each side it can fly ahead with, at the speed it has now. So
//! one sees what turning it around is worth.
//!
//! The engines of the game data, corrected by what the g-meter shows of the
//! load and the power (`svc_nav::Load`), without boost.
//!
//! **Gate.** A layer of the overlay, and the telemetry's opt-in. Local reads
//! only, no network.
//!
//! **Cost.** A comparison per frame and six short sums five times a second
//! while the layer is on. Of the game data it holds a ship's figures.

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use svc_nav::{Load, Ship, Stops, Thrust};
use svc_telemetry::{Frame, QuantumState};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::data::{cooked_for, release_if_hidden};
use crate::overlay::{Showing, showing};

pub(crate) const LAYER: &str = "stops";
const EVENT: &str = "overlay:stops";
/// It changes no more often than this.
const EVERY: Duration = Duration::from_millis(200);
/// It comes up from this speed on, m/s, and goes below that one.
const COMES: f32 = 30.0;
const GOES: f32 = 20.0;

#[derive(Default)]
struct Layer {
    on: bool,
    last: Option<Instant>,
    reading: bool,
    /// The ship, and what pushes it; `None` for one this build has none of.
    ship: Option<(String, Option<(Ship, Thrust)>)>,
    load: Load,
    shown: Option<Stops>,
}

static STATE: LazyLock<Mutex<Layer>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, Layer> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follow the switches.
pub(crate) fn sync(app: &AppHandle) {
    let on = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        s.overlay_enabled && s.telemetry_enabled && s.overlay_layers.iter().any(|l| l == LAYER)
    };
    state().on = on;
    if !on {
        stop(app);
    }
}

/// Nothing comes for a while (menus, loading): the load stays known.
pub(crate) fn on_quiet(app: &AppHandle) {
    show(app, None);
}

/// The stream has ended.
pub(crate) fn stop(app: &AppHandle) {
    state().load = Load::default();
    show(app, None);
}

fn show(app: &AppHandle, view: Option<Stops>) {
    let mut state = state();
    if state.shown == view {
        return;
    }
    state.shown = view;
    drop(state);
    let _ = app.emit(EVENT, view);
}

/// The distances as they are now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_stops_state() -> Option<Stops> {
    state().shown
}

/// How fast the ship flies, m/s, and the air there; `None` landed, in quantum
/// travel and while it is `slow`er.
fn flies(frame: &Frame, slow: f32) -> Option<(f64, f64)> {
    let vehicle = frame.vehicle.as_ref()?;
    let jumps = (vehicle.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling);
    let flight = vehicle.flight.as_ref().filter(|f| !f.landed && !jumps)?;
    let i = &flight.instruments;
    (i.speed >= slow).then(|| (f64::from(i.speed), f64::from(i.atmospheric_density)))
}

/// A frame of the stream, received at `ms`.
pub(crate) fn on_frame(app: &AppHandle, ms: i64, frame: &Frame) {
    let mut state = state();
    if !state.on {
        return;
    }
    let class = frame.vehicle.as_ref().map(|v| v.class_name.as_str());
    let of =
        (state.ship.as_ref()).and_then(|(ship, of)| (Some(ship.as_str()) == class).then_some(*of));
    if let (None, Some(class), false) = (of, class, state.reading) {
        state.reading = true;
        tauri::async_runtime::spawn(read(app.clone(), class.to_owned()));
    }
    let of = of.flatten();
    if let Some((_, thrust)) = &of {
        // Every frame: a steady push is short.
        state.load.frame(ms, frame, thrust);
    }
    if state.last.is_some_and(|l| l.elapsed() < EVERY) {
        return;
    }
    state.last = Some(Instant::now());
    let slow = if state.shown.is_some() { GOES } else { COMES };
    let weaker = state.load.weaker();
    drop(state);
    let view = (of.zip(flies(frame, slow)))
        .filter(|_| matches!(showing(), Showing::Game | Showing::Debug))
        .map(|((ship, thrust), (speed, air))| thrust.stops(&ship, weaker, speed, air));
    show(app, view);
}

/// Read what pushes the ship. One the data does not have is not asked for
/// again.
async fn read(app: AppHandle, class: String) {
    let of = match crate::session_names::default_channel(&app).await {
        Some(channel) => (cooked_for(&app, &channel).await.ok())
            .and_then(|c| crate::nav::ship(&c, &class).zip(crate::nav::thrust(&c, &class))),
        None => None,
    };
    release_if_hidden(&app);
    let mut state = state();
    state.reading = false;
    state.ship = Some((class, of));
}
