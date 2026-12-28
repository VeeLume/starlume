//! "No air", over the game and spoken, while one breathes none: without a
//! helmet where there is no air, or with nothing left in the suit. There one
//! often hears nothing of the game, and the health goes unnoticed.
//!
//! **How it is told.** The stream does not say whether the helmet is on, but
//! what one breathes: full for minutes in a vacuum with the helmet on, at 0
//! half a second after stepping into one without (recorded, 5.0). It is also
//! full while the game loads, with no air and the helmet off. Where the air
//! runs out slowly it falls in steps with the pressure: the health held at
//! 0.13 and went from 0.10 on, whatever the stream said of the air being
//! breathable ([`LITTLE`]).
//!
//! **Gate.** The sign is a layer of the overlay, the voice a switch of its
//! own that needs no overlay; both take the telemetry's opt-in. Local reads
//! only, no network.
//!
//! **Cost.** A comparison per telemetry frame; the sound while its switch is
//! on.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use svc_telemetry::{Actor, Frame};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::error::AppError;
use crate::spoken::Sound;

pub(crate) const LAYER: &str = "air";
const EVENT: &str = "overlay:air";

/// Less than this part of a full breath is too little: in a ship whose air
/// ran out (2026-12-28) that was 26 s before it cost health.
const LITTLE: f32 = 0.2;
/// The sign is up for so long at least, ms: a gap in the air may take a
/// second only, and it has to be read.
const LEAST: i64 = 3000;
/// It goes so long after the last such frame, ms.
const STAYS: i64 = 500;
/// A frame's word counts for so long.
const FRESH: Duration = Duration::from_millis(600);

/// The spoken warning ([`AppSettings::no_air`](crate::settings::AppSettings::no_air)).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct NoAirSettings {
    /// Default OFF.
    pub on: bool,
    /// Per cent.
    pub volume: u8,
}

impl Default for NoAirSettings {
    fn default() -> Self {
        Self {
            on: false,
            volume: 70,
        }
    }
}

/// The sign while it is up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NoAirView {
    /// Percent.
    pub health: u8,
}

/// Whether one breathes nothing, or too little, and lives.
fn chokes(actor: &Actor) -> bool {
    let (now, full) = (actor.oxygen.current, actor.oxygen.max);
    full > 0.0 && actor.health.current > 0.0 && now < full * LITTLE
}

#[derive(Default)]
struct Watch {
    /// Since when it is so, and when it last was, ms.
    times: Option<(i64, i64)>,
}

impl Watch {
    fn frame(&mut self, ms: i64, actor: &Actor) -> Option<NoAirView> {
        // Over, or the clock was set back.
        (self.times)
            .take_if(|(since, last)| ms < *last || (ms - *since >= LEAST && ms - *last >= STAYS));
        if chokes(actor) {
            let since = self.times.map_or(ms, |(since, _)| since);
            self.times = Some((since, ms));
        }
        let up = self.times.is_some();
        let health = actor.health.current / actor.health.max.max(1.0) * 100.0;
        (up && health > 0.0).then(|| NoAirView {
            health: health.ceil().clamp(0.0, 100.0) as u8,
        })
    }
}

#[derive(Default)]
struct State {
    /// The sign, and the voice.
    signs: bool,
    speaks: bool,
    volume: u8,
    watch: Watch,
    shown: Option<NoAirView>,
    /// When the last frame said so.
    said: Option<Instant>,
    speaking: bool,
    sound: Option<Arc<Sound>>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follow the switches and the volume.
pub(crate) fn sync(app: &AppHandle) {
    let (signs, speaks, volume) = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        let layer = s.overlay_enabled && s.overlay_layers.iter().any(|l| l == LAYER);
        (
            s.telemetry_enabled && layer,
            s.telemetry_enabled && s.no_air.on,
            s.no_air.volume,
        )
    };
    let mut state = state();
    state.signs = signs;
    state.volume = volume;
    let begins = speaks && !state.speaks;
    state.speaks = speaks;
    if !speaks {
        state.sound = None;
        state.said = None;
    }
    drop(state);
    if !signs {
        show(app, None);
    }
    if begins {
        // Ready before it is needed.
        tauri::async_runtime::spawn_blocking(|| {
            let sound = Arc::new(make());
            let mut state = self::state();
            if state.speaks {
                state.sound = Some(sound);
            }
        });
    }
}

/// The stream has ended, or is quiet (menus, loading): nothing to warn of.
pub(crate) fn stop(app: &AppHandle) {
    let mut state = state();
    state.watch = Watch::default();
    state.said = None;
    drop(state);
    show(app, None);
}

fn show(app: &AppHandle, view: Option<NoAirView>) {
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
pub(crate) fn no_air_state() -> Option<NoAirView> {
    state().shown
}

/// A frame of the stream, received at `ms`.
pub(crate) fn on_frame(app: &AppHandle, ms: i64, frame: &Frame) {
    let Some(actor) = frame.actor.as_ref() else {
        return;
    };
    let mut state = state();
    if !state.signs && !state.speaks {
        return;
    }
    let view = state.watch.frame(ms, actor).filter(|_| state.signs);
    state.said = (state.speaks && chokes(actor)).then(Instant::now);
    if state.said.is_some()
        && !state.speaking
        && let Some(sound) = state.sound.clone()
    {
        state.speaking = true;
        std::thread::spawn(move || speak(&sound));
    }
    drop(state);
    show(app, view);
}

/// Again and again until it is over, the words to their end.
fn speak(sound: &Sound) {
    loop {
        let volume = {
            let mut state = state();
            if !state.said.is_some_and(|s| s.elapsed() <= FRESH) {
                state.speaking = false;
                return;
            }
            state.volume
        };
        if !sound.play(volume) {
            // No way to play it: not tried again at every frame's pace.
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

fn make() -> Sound {
    Sound::make("No air! Helmet!")
}

/// Hear it once.
#[tauri::command]
#[specta::specta]
pub(crate) async fn no_air_test(volume: u8) -> Result<(), AppError> {
    let held = state().sound.clone();
    let played = tauri::async_runtime::spawn_blocking(move || {
        held.unwrap_or_else(|| Arc::new(make())).play(volume)
    })
    .await
    .unwrap_or_default();
    played
        .then_some(())
        .ok_or_else(|| AppError::Internal("Windows could not play the sound".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(oxygen: f32, health: f32, breathable: bool) -> Actor {
        let mut a = Actor::default();
        (a.oxygen.current, a.oxygen.max) = (oxygen, 1.0);
        (a.health.current, a.health.max) = (health, 100.0);
        a.breathable = breathable;
        a
    }

    #[test]
    fn a_gap_in_the_air_without_a_helmet() {
        // As recorded: a moment without air, and half a second later nothing
        // to breathe for a second.
        let mut w = Watch::default();
        assert_eq!(w.frame(0, &actor(1.0, 99.0, false)), None);
        assert_eq!(w.frame(50, &actor(1.0, 99.0, true)), None);
        let up = Some(NoAirView { health: 99 });
        assert_eq!(w.frame(570, &actor(0.0, 98.69, true)), up);
        // It can be read, not only seen to flash.
        assert_eq!(w.frame(1630, &actor(1.0, 98.69, true)), up);
        assert_eq!(w.frame(3500, &actor(1.0, 98.69, true)), up);
        assert_eq!(w.frame(3600, &actor(1.0, 98.69, true)), None);
    }

    #[test]
    fn it_goes_with_the_helmet_on_not_with_the_health_back() {
        // As recorded: eight seconds in space without one.
        let mut w = Watch::default();
        for ms in (0..=8000).step_by(50) {
            assert!(
                w.frame(ms, &actor(0.0, 79.0 - ms as f32 / 190.0, false))
                    .is_some()
            );
        }
        let on = actor(1.0, 33.87, false);
        assert!(w.frame(8050, &on).is_some());
        assert_eq!(w.frame(8500, &on), None);
        // Off again: a sign of its own.
        assert!(w.frame(9000, &actor(0.0, 33.0, false)).is_some());
        assert!(w.frame(11_900, &on).is_some());
        assert_eq!(w.frame(12_000, &on), None);
    }

    #[test]
    fn a_ship_that_loses_its_air_warns_before_it_hurts() {
        // As recorded, over 75 s; no longer breathable from 0.534 on.
        for breath in [0.885, 0.666, 0.534, 0.427, 0.403, 0.3, 0.234] {
            assert!(!chokes(&actor(breath, 98.69, breath > 0.6)), "{breath}");
        }
        // The health went from 0.103 on.
        for breath in [0.186, 0.141, 0.131, 0.103, 0.08] {
            assert!(chokes(&actor(breath, 98.69, false)), "{breath}");
        }
    }

    #[test]
    fn no_word_with_the_helmet_on_or_in_thin_air() {
        // A vacuum with the helmet on, and the loading screen.
        assert!(!chokes(&actor(1.0, 99.0, false)));
        // Thin air one can breathe.
        assert!(!chokes(&actor(0.608, 100.0, true)));
        // Dead, or no character yet.
        assert!(!chokes(&actor(0.0, 0.0, false)));
        assert!(!chokes(&Actor::default()));
    }

    #[test]
    fn old_settings_keep_the_voice_off() {
        let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.no_air, NoAirSettings::default());
        assert!(!old.no_air.on);
    }

    /// When the sign comes up along a recorded session (`STARLUME_CAPTURE`).
    #[test]
    #[ignore = "needs STARLUME_CAPTURE"]
    fn a_recorded_session_brings_the_sign_up() {
        let file = std::env::var_os("STARLUME_CAPTURE").expect("set STARLUME_CAPTURE");
        let frames = svc_telemetry::capture::read(std::path::Path::new(&file)).unwrap();
        let (mut watch, mut up) = (Watch::default(), false);
        for (ms, frame) in &frames {
            let Some(actor) = frame.actor.as_ref() else {
                continue;
            };
            let view = watch.frame(*ms, actor);
            if view.is_some() != up {
                up = view.is_some();
                let min = (ms - frames[0].0) as f64 / 60_000.0;
                println!("{min:.3} min: {view:?}");
            }
        }
        println!("{} frames", frames.len());
    }
}
