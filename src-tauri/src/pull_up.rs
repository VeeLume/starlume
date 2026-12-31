//! "Pull up", spoken, when the ship is about to hit the ground hard
//! (`svc_nav::PullUp`), with or without a target. Fast in navigation mode it
//! is "S C M" first: leaving that mode brakes hardest.
//!
//! The sign over the game is a warning of the overlay
//! (`AppSettings::flight_warning`); the voice needs no overlay.
//!
//! **Gate.** Its own opt-in (`pull_up`), or the sign's switch, and the telemetry's: that has the
//! ship's height and speed. The voice is Windows' own, on this computer; no
//! network.
//!
//! **Cost.** A few sums per telemetry frame. The sound, some 100 kB, is made
//! when the switch goes on and let go with it. Where the ship would hit the
//! ground is looked up every [`EVERY`] while its position is known off the
//! game's display (`nav_display.rs`). For that the planet's ground (some
//! hundred MB, shared with the map and the overlay) is held while one flies
//! near it.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use svc_data::ships::AirDensity;
use svc_maps::Terrain;
use svc_nav::{ByHeight, Call, PullUp, Ship};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::data::{cooked_for, install_for, release_if_hidden};
use crate::error::AppError;
use crate::spoken::Sound;

const EVENT: &str = "overlay:pull";
/// A frame's word counts for so long.
const FRESH: Duration = Duration::from_millis(600);
/// The way ahead is looked at this often.
const EVERY: Duration = Duration::from_millis(200);
/// Lower than this the ground is wanted, m, and higher than this let go.
const NEAR: f32 = 60_000.0;
const FAR: f32 = 80_000.0;

/// The spoken warning ([`AppSettings::pull_up`](crate::settings::AppSettings::pull_up)).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct PullUpSettings {
    /// Default OFF.
    pub on: bool,
    /// Per cent.
    pub volume: u8,
}

impl Default for PullUpSettings {
    fn default() -> Self {
        Self {
            on: false,
            volume: 70,
        }
    }
}

/// The sign over the game while it is up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PullUpView {
    /// Leaving navigation mode comes first: that brakes hardest.
    pub combat: bool,
}

#[derive(Default)]
struct State {
    /// The voice or the sign.
    on: bool,
    speaks: bool,
    signs: bool,
    volume: u8,
    warning: PullUp,
    /// The ship and what slows it.
    ship: Option<(String, Ship)>,
    reading: bool,
    /// The body the ship flies over and its ground; no ground: it has none.
    ground: Option<(String, Option<Arc<Terrain>>)>,
    ground_reading: bool,
    /// The same body and its air.
    air: Option<(String, Option<AirDensity>)>,
    air_reading: bool,
    looking: bool,
    looked: Option<Instant>,
    /// When the last frame said so, and what.
    said: Option<(Instant, Call)>,
    shown: Option<PullUpView>,
    speaking: bool,
    sounds: Option<Arc<Sounds>>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follow the switch and the volume.
pub(crate) fn sync(app: &AppHandle) {
    let (speaks, signs, volume) = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        let on = s.telemetry_enabled;
        (
            on && s.pull_up.on,
            on && s.flight_warning("pull"),
            s.pull_up.volume,
        )
    };
    let mut state = state();
    state.volume = volume;
    if !speaks && !signs {
        *state = State {
            volume,
            speaking: state.speaking,
            shown: state.shown,
            ..State::default()
        };
        drop(state);
        return show(app, None);
    }
    let begins = speaks && !state.speaks;
    (state.on, state.speaks, state.signs) = (true, speaks, signs);
    if !speaks {
        state.sounds = None;
    }
    drop(state);
    if !signs {
        show(app, None);
    }
    if !begins {
        return;
    }
    // Ready before it is needed.
    tauri::async_runtime::spawn_blocking(|| {
        let sounds = Arc::new(Sounds::make());
        let mut state = self::state();
        if state.speaks {
            state.sounds = Some(sounds);
        }
    });
}

/// Without the stream there is nothing to warn of.
pub(crate) fn on_stream_ended() {
    let mut state = state();
    state.warning = PullUp::default();
    state.said = None;
    state.ground = None;
    state.air = None;
}

/// Nothing comes for a while (menus, loading), or no more: no sign.
pub(crate) fn on_quiet(app: &AppHandle) {
    show(app, None);
}

fn show(app: &AppHandle, view: Option<PullUpView>) {
    let mut state = state();
    if state.shown == view {
        return;
    }
    state.shown = view;
    drop(state);
    let _ = app.emit(EVENT, view);
}

/// The sign as it is now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn pull_up_state() -> Option<PullUpView> {
    state().shown
}

/// Look where the ship would hit the ground, and see to it that the ground is
/// at hand while that can be told.
fn look(app: &AppHandle, ms: i64, frame: &svc_telemetry::Frame, ship: Ship) {
    let flight = frame.vehicle.as_ref().and_then(|v| v.flight.as_ref());
    let flight = flight.filter(|f| !f.landed).map(|f| &f.instruments);
    let altitude = flight.and_then(|i| i.altitude);
    let body = crate::nav::read(|t| t.state().filter(|_| t.placed()).map(|h| h.body));
    let mut state = state();
    if !state.on {
        return;
    }
    let air = (state.air.as_ref()).filter(|a| Some(&a.0) == body.as_ref());
    let air = air.and_then(|a| a.1);
    let held = state.ground.as_ref().map(|g| g.0.as_str());
    let near = altitude.is_some_and(|a| a < if held.is_some() { FAR } else { NEAR });
    // Landed or away: it is read again in a second or two.
    let Some(flight) = flight.filter(|_| near) else {
        state.ground = None;
        return;
    };
    // Not known right now, it often is again at the next look.
    let Some(body) = body else {
        return;
    };
    if held != Some(body.as_str()) {
        state.ground = None;
        if !state.ground_reading {
            state.ground_reading = true;
            tauri::async_runtime::spawn(read_ground(app.clone(), body));
        }
        return;
    }
    let ground = state.ground.as_ref().and_then(|g| g.1.clone());
    let Some(ground) = ground.filter(|_| !state.looking) else {
        return;
    };
    state.looking = true;
    drop(state);
    let reach = PullUp::reach(f64::from(flight.speed));
    // The heights take a moment: not on the stream's task.
    tauri::async_runtime::spawn_blocking(move || {
        let impact = crate::nav::read(|t| t.impact(reach, &|p| ground.height(p)));
        let mut state = self::state();
        state.looking = false;
        if let Some(impact) = impact {
            with_air(air, |air| {
                state.warning.mapped(ms, impact.as_ref(), &ship, air)
            });
        }
    });
}

/// The air by height, as the braking asks for it.
fn with_air<T>(air: Option<AirDensity>, f: impl FnOnce(ByHeight) -> T) -> T {
    match air {
        Some(air) => f(Some(&|high| air.at(high))),
        None => f(None),
    }
}

/// The air of the body the ship is at, precisely or not.
async fn read_air(app: AppHandle, body: String) {
    let air = match crate::session_names::default_channel(&app).await {
        Some(channel) => (cooked_for(&app, &channel).await.ok()).and_then(|c| c.star_air(&body)),
        None => None,
    };
    release_if_hidden(&app);
    let mut state = state();
    state.air_reading = false;
    if state.on {
        state.air = Some((body, air));
    }
}

async fn read_ground(app: AppHandle, body: String) {
    let mut ground = None;
    if let Some(channel) = crate::session_names::default_channel(&app).await
        && let Ok(install) = install_for(&app, &channel).await
        && let Ok(cooked) = cooked_for(&app, &channel).await
    {
        let data = app.state::<AppState>().data.clone();
        let id = body.clone();
        ground = tauri::async_runtime::spawn_blocking(move || {
            (data.terrain_aside(&install, cooked.star_body(&id)?))
                .inspect_err(|e| tracing::warn!("pull up: no ground ahead: {e:#}"))
                .ok()?
        })
        .await
        .unwrap_or_default();
        release_if_hidden(&app);
    }
    let mut state = state();
    state.ground_reading = false;
    if state.on {
        state.ground = Some((body, ground));
    }
}

/// A frame of the stream, received at `ms`.
pub(crate) fn on_frame(app: &AppHandle, ms: i64, frame: &svc_telemetry::Frame) {
    if !state().on {
        return;
    }
    // Never one lock inside the other.
    let body = crate::nav::read(|t| t.state().map(|h| h.body));
    let mut state = state();
    let ship = frame.vehicle.as_ref().map(|v| v.class_name.as_str());
    let known = state.ship.as_ref().filter(|s| Some(s.0.as_str()) == ship);
    let slows = known.map_or_else(Ship::default, |s| s.1);
    if let (Some(ship), None, false) = (ship, known, state.reading) {
        state.reading = true;
        tauri::async_runtime::spawn(read(app.clone(), ship.to_owned()));
    }
    if state.looked.is_none_or(|l| l.elapsed() >= EVERY) {
        state.looked = Some(Instant::now());
        drop(state);
        look(app, ms, frame, slows);
        state = self::state();
    }
    let held = state.air.as_ref().filter(|a| Some(&a.0) == body.as_ref());
    let air = held.and_then(|a| a.1);
    if let (Some(body), None, false) = (body, held, state.air_reading) {
        state.air_reading = true;
        tauri::async_runtime::spawn(read_air(app.clone(), body));
    }
    if !with_air(air, |air| state.warning.frame(ms, frame, &slows, air)) {
        state.said = None;
        drop(state);
        return show(app, None);
    }
    let call = Call::first(frame, &slows);
    state.said = Some((Instant::now(), call));
    let signs = state.signs;
    if !state.speaking
        && let Some(sounds) = state.sounds.clone()
    {
        state.speaking = true;
        std::thread::spawn(move || speak(&sounds));
    }
    drop(state);
    if signs {
        let combat = call == Call::Combat;
        show(app, Some(PullUpView { combat }));
    }
}

/// Again and again until it is over, the words to their end.
fn speak(sounds: &Sounds) {
    loop {
        let (call, volume) = {
            let mut state = state();
            let said = state.said.filter(|s| s.0.elapsed() <= FRESH);
            let Some((_, call)) = said.filter(|_| state.speaks) else {
                state.speaking = false;
                return;
            };
            (call, state.volume)
        };
        if !sounds.of(call).play(volume) {
            // No way to play it: not tried again at every frame's pace.
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

async fn read(app: AppHandle, ship: String) {
    let slows = match crate::session_names::default_channel(&app).await {
        Some(channel) => (cooked_for(&app, &channel).await.ok())
            .and_then(|cooked| crate::nav::ship(&cooked, &ship)),
        None => None,
    };
    release_if_hidden(&app);
    let mut state = state();
    state.reading = false;
    state.ship = Some((ship, slows.unwrap_or_default()));
}

/// Hear both once, as in a dive.
#[tauri::command]
#[specta::specta]
pub(crate) async fn pull_up_test(volume: u8) -> Result<(), AppError> {
    let held = state().sounds.clone();
    let played = tauri::async_runtime::spawn_blocking(move || {
        let sounds = held.unwrap_or_else(|| Arc::new(Sounds::make()));
        [Call::Combat, Call::PullUp].map(|call| sounds.of(call).play(volume)) == [true; 2]
    })
    .await
    .unwrap_or_default();
    played
        .then_some(())
        .ok_or_else(|| AppError::Internal("Windows could not play the sound".into()))
}

struct Sounds {
    combat: Sound,
    pull_up: Sound,
}

impl Sounds {
    fn make() -> Self {
        Self {
            // Letter by letter.
            combat: Sound::make("S C M!"),
            pull_up: Sound::make("Pull up!"),
        }
    }

    fn of(&self, call: Call) -> &Sound {
        match call {
            Call::Combat => &self.combat,
            Call::PullUp => &self.pull_up,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_keep_it_off() {
        let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.pull_up, PullUpSettings::default());
        assert!(!old.pull_up.on);
    }
}
