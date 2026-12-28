//! The overlay's thirst and hunger layer: how full one is while one drinks or
//! eats, and a reminder some time before the game's icon turns red.
//!
//! The game shows each as a percentage while it falls. After food or drink a
//! value holds still for a while (seen: up to an hour and a half), and just
//! then the game hides it, so nobody sees what a sip has done. Its icon is
//! yellow below 40 and red below 25 (162 screenshots beside the recorded
//! telemetry, 5.0).
//!
//! **Gate.** The overlay's switch, this layer's, and the telemetry's own
//! opt-in. Local reads only, no network.
//!
//! **Cost.** A few comparisons per telemetry frame while the layer is on, and
//! an event only when a figure on the strip changes.

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use svc_telemetry::Frame;
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;

pub(crate) const LAYER: &str = "needs";
const EVENT: &str = "overlay:needs";

/// What each loses a minute sitting down, the least there is while it falls
/// (recorded, 5.0: 0.67 and 0.44; on foot about half as much again).
const THIRST: f64 = 0.67;
const HUNGER: f64 = 0.44;
/// Below this the game's icon is red.
const RED: f64 = 25.0;
/// A chip, below the game's own cards, stays so long after the last sip or
/// bite, s,
const STAYS: f64 = 15.0;
/// once that has done this much.
const DID: f64 = 1.0;
/// It comes up for as long when it turns red in so many minutes.
const SOON: [f64; 2] = [30.0, 10.0];
/// How fast one falls is measured over at most and at least so long, s,
const WINDOW: f64 = 600.0;
const LEAST: f64 = 120.0;
/// noted down every so often, s.
const NOTE: f64 = 10.0;
/// After a pause this long nothing before it counts, s: another character, or
/// the same one after a respawn.
const PAUSE: f64 = 60.0;

/// When the chips show
/// ([`AppSettings::overlay_needs`](crate::settings::AppSettings::overlay_needs)).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayNeedsSettings {
    /// Always there, not only for a moment.
    pub keep: bool,
    /// What does not bring one up: `rise` (eating and drinking), `soon` (one
    /// turns red before long). Default: none.
    pub hidden: Vec<String>,
}

/// Thirst or hunger, as its chip shows it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NeedView {
    /// Percent, cut off as the game does.
    pub level: u8,
    /// So much of it came from what one just ate or drank.
    pub gain: Option<u8>,
    /// The reminder: minutes until the game shows it in red, about.
    pub soon: Option<u32>,
}

/// The chips that are up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayNeedsView {
    pub thirst: Option<NeedView>,
    pub hunger: Option<NeedView>,
}

/// One of the two over time.
struct Need {
    /// What it loses a minute at least.
    least: f64,
    level: f64,
    /// Since it last rose: when, and how high it was, the last minutes.
    notes: VecDeque<(f64, f64)>,
    /// From where the last meal took it up, and when the last bite was.
    rise: Option<(f64, f64)>,
    /// Which of [`SOON`] it has passed since it last rose. Sitting down gives
    /// minutes back: each is said once all the same.
    passed: usize,
    /// When it came below one of them, s.
    said: Option<f64>,
}

impl Need {
    fn new(t: f64, level: f64, least: f64) -> Self {
        let mut need = Self {
            least,
            level,
            notes: VecDeque::from([(t, level)]),
            rise: None,
            passed: 0,
            said: None,
        };
        need.passes(t);
        need
    }

    /// Whether it has come below another of [`SOON`].
    fn passes(&mut self, t: f64) -> bool {
        let lasts = self.lasts(t);
        let passed = SOON.iter().filter(|m| lasts <= **m).count();
        let more = passed > self.passed;
        self.passed = self.passed.max(passed);
        more
    }

    fn set(&mut self, t: f64, level: f64) {
        let rose = level > self.level;
        if rose {
            let from = match self.rise {
                Some((from, last)) if t - last < STAYS => from,
                _ => self.level,
            };
            self.rise = Some((from, t));
            // It ticks up a little now and then: that is no meal.
            if level - from >= DID {
                self.passed = 0;
                self.said = None;
            }
            self.notes.clear();
        }
        self.level = level;
        if self.notes.back().is_none_or(|n| t - n.0 >= NOTE) {
            self.notes.push_back((t, level));
        }
        while self.notes.front().is_some_and(|n| t - n.0 > WINDOW) {
            self.notes.pop_front();
        }
        // A sip that leaves it low shows itself.
        if self.passes(t) && !rose {
            self.said = Some(t);
        }
    }

    /// What the meal of a moment ago has done.
    fn gain(&self, t: f64) -> Option<f64> {
        let (from, last) = self.rise?;
        let gain = self.level - from;
        (t - last < STAYS && gain >= DID).then_some(gain)
    }

    /// Minutes until it is red.
    fn lasts(&self, t: f64) -> f64 {
        let measured = (self.notes.front())
            .filter(|n| t - n.0 >= LEAST)
            .map_or(0.0, |n| (n.1 - self.level) / (t - n.0) * 60.0);
        (self.level - RED) / measured.max(self.least)
    }

    /// Its chip, while there is something to say.
    fn view(&self, t: f64, settings: &OverlayNeedsSettings) -> Option<NeedView> {
        let on = |part: &str| !settings.hidden.iter().any(|h| h == part);
        let gain = self.gain(t).filter(|_| on("rise"));
        let soon = (self.said)
            .filter(|s| on("soon") && t - s < STAYS)
            .map(|_| self.lasts(t).max(0.0).round() as u32);
        (settings.keep || gain.is_some() || soon.is_some()).then(|| NeedView {
            level: self.level.clamp(0.0, 100.0) as u8,
            gain: gain.map(|g| g.round() as u8),
            soon,
        })
    }
}

struct Needs {
    t: f64,
    thirst: Need,
    hunger: Need,
}

impl Needs {
    fn new(t: f64, thirst: f64, hunger: f64) -> Self {
        Self {
            t,
            thirst: Need::new(t, thirst, THIRST),
            hunger: Need::new(t, hunger, HUNGER),
        }
    }

    fn set(&mut self, t: f64, thirst: f64, hunger: f64) {
        self.thirst.set(t, thirst);
        self.hunger.set(t, hunger);
        self.t = t;
    }

    fn view(&self, settings: &OverlayNeedsSettings) -> Option<OverlayNeedsView> {
        let thirst = self.thirst.view(self.t, settings);
        let hunger = self.hunger.view(self.t, settings);
        (thirst.is_some() || hunger.is_some()).then_some(OverlayNeedsView { thirst, hunger })
    }
}

#[derive(Default)]
struct Layer {
    on: bool,
    settings: OverlayNeedsSettings,
    needs: Option<Needs>,
    shown: Option<OverlayNeedsView>,
}

static STATE: LazyLock<Mutex<Layer>> = LazyLock::new(Mutex::default);

fn state() -> std::sync::MutexGuard<'static, Layer> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Follow the switches.
pub(crate) fn sync(app: &AppHandle) {
    let (on, settings) = {
        let state = app.state::<AppState>();
        let s = state.settings.lock().unwrap();
        let on =
            s.overlay_enabled && s.telemetry_enabled && s.overlay_layers.iter().any(|l| l == LAYER);
        (on, s.overlay_needs.clone())
    };
    let mut state = state();
    state.on = on;
    state.settings = settings;
    drop(state);
    if !on {
        stop(app);
    }
}

/// Nothing to show any more: the stream has ended, or the layer is off.
pub(crate) fn stop(app: &AppHandle) {
    state().needs = None;
    show(app, None);
}

/// The stream is quiet (menus, loading).
pub(crate) fn on_quiet(app: &AppHandle) {
    show(app, None);
}

fn show(app: &AppHandle, view: Option<OverlayNeedsView>) {
    let mut state = state();
    if state.shown == view {
        return;
    }
    state.shown = view;
    drop(state);
    let _ = app.emit(EVENT, view);
}

/// The chips as they are now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_needs_state() -> Option<OverlayNeedsView> {
    state().shown
}

/// Thirst and hunger in a frame, in percent; `None` without a character.
fn levels(frame: &Frame) -> Option<(f64, f64)> {
    let actor = frame.actor.as_ref()?;
    let percent = |now: f32, max: f32| (max > 0.0).then(|| f64::from(now) / f64::from(max) * 100.0);
    Some((
        percent(actor.thirst.current, actor.thirst.max)?,
        percent(actor.hunger.current, actor.hunger.max)?,
    ))
}

/// A frame of the stream, received at `ms`.
pub(crate) fn on_frame(app: &AppHandle, ms: i64, frame: &Frame) {
    let view = {
        let mut state = state();
        if !state.on {
            return;
        }
        let Some((thirst, hunger)) = levels(frame) else {
            return;
        };
        follow(&mut state.needs, ms as f64 / 1000.0, thirst, hunger);
        let state = &*state;
        state.needs.as_ref().and_then(|n| n.view(&state.settings))
    };
    show(app, view);
}

fn follow(needs: &mut Option<Needs>, t: f64, thirst: f64, hunger: f64) {
    match needs {
        Some(n) if (0.0..PAUSE).contains(&(t - n.t)) => n.set(t, thirst, hunger),
        _ => *needs = Some(Needs::new(t, thirst, hunger)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten times a second: so many seconds from one level to another.
    fn run(n: &mut Needs, s: f64, thirst: f64, hunger: f64) {
        let (t, a, b) = (n.t, n.thirst.level, n.hunger.level);
        for i in 1..=(s * 10.0) as u32 {
            let part = f64::from(i) / (s * 10.0);
            let of = |from: f64, to: f64| from + (to - from) * part;
            n.set(t + s * part, of(a, thirst), of(b, hunger));
        }
    }

    fn view(n: &Needs) -> Option<OverlayNeedsView> {
        n.view(&OverlayNeedsSettings::default())
    }

    fn thirst(n: &Needs) -> Option<NeedView> {
        view(n).and_then(|v| v.thirst)
    }

    #[test]
    fn it_shows_how_full_a_drink_makes_and_goes_again() {
        let mut n = Needs::new(0.0, 30.0, 61.0);
        run(&mut n, 60.0, 29.33, 60.56);
        assert_eq!(view(&n), None);
        run(&mut n, 5.0, 69.0, 60.52);
        let v = view(&n).unwrap();
        let of = |level, gain| NeedView {
            level,
            gain: Some(gain),
            soon: None,
        };
        // Hunger has nothing to say.
        assert_eq!((v.thirst, v.hunger), (Some(of(69, 40)), None));
        // Another sip in between counts with it.
        run(&mut n, 10.0, 69.0, 60.45);
        run(&mut n, 2.0, 78.0, 60.44);
        assert_eq!(thirst(&n), Some(of(78, 49)));
        run(&mut n, 14.0, 78.0, 60.3);
        assert!(view(&n).is_some());
        run(&mut n, 2.0, 78.0, 60.3);
        assert_eq!(view(&n), None);
    }

    #[test]
    fn it_reminds_once_before_it_turns_red() {
        let mut n = Needs::new(0.0, 46.0, 90.0);
        // 21 above red at 0.67 a minute: 31 minutes.
        run(&mut n, 60.0, 45.33, 89.56);
        assert_eq!(view(&n), None);
        run(&mut n, 30.0, 44.995, 89.34);
        assert_eq!(thirst(&n).unwrap().soon, Some(30));
        let never = OverlayNeedsSettings {
            hidden: vec!["soon".into()],
            ..Default::default()
        };
        assert_eq!(n.view(&never), None);
        run(&mut n, 30.0, 44.66, 89.12);
        assert_eq!(view(&n), None);
        // Twice as fast and back again, or a tick up: 30 is not said again.
        let said = n.thirst.said;
        run(&mut n, 200.0, 40.2, 86.2);
        run(&mut n, 0.1, 40.3, 86.2);
        run(&mut n, 700.0, 32.38, 81.1);
        assert_eq!(n.thirst.said, said);
        run(&mut n, 66.0, 31.64, 80.62);
        assert_eq!(thirst(&n).unwrap().soon, Some(10));
        // Drinking answers it.
        run(&mut n, 2.0, 60.0, 80.6);
        assert_eq!(thirst(&n).unwrap().soon, None);
    }

    #[test]
    fn it_counts_with_how_fast_it_falls_now() {
        // Running: twice as fast as sitting down.
        let mut n = Needs::new(0.0, 65.0, 100.0);
        run(&mut n, 300.0, 65.0 - 1.34 * 5.0, 100.0);
        // (58.3 - 25) / 1.34 is 24.9.
        assert_eq!(n.thirst.lasts(n.t).round(), 25.0);
        assert_eq!(n.thirst.passed, 1);
    }

    #[test]
    fn it_can_stay_up() {
        let keep = OverlayNeedsSettings {
            keep: true,
            ..Default::default()
        };
        let v = Needs::new(0.0, 13.4, 100.0).view(&keep).unwrap();
        assert_eq!(
            (v.thirst.unwrap().level, v.hunger.unwrap().level),
            (13, 100)
        );
    }

    #[test]
    fn a_pause_starts_anew() {
        let mut needs = Some(Needs::new(0.0, 10.0, 10.0));
        follow(&mut needs, 90.0, 100.0, 100.0);
        assert_eq!(view(needs.as_ref().unwrap()), None);
        follow(&mut needs, 90.1, 100.0, 100.0);
        assert_eq!(view(needs.as_ref().unwrap()), None);
    }

    /// When the strip comes up along a recorded session (`STARLUME_CAPTURE`).
    #[test]
    #[ignore = "needs STARLUME_CAPTURE"]
    fn a_recorded_session_brings_it_up() {
        let file = std::env::var_os("STARLUME_CAPTURE").expect("set STARLUME_CAPTURE");
        let frames = svc_telemetry::capture::read(std::path::Path::new(&file)).unwrap();
        let (mut needs, mut last) = (None, [false; 2]);
        for (ms, frame) in &frames {
            let Some((thirst, hunger)) = levels(frame) else {
                continue;
            };
            follow(&mut needs, *ms as f64 / 1000.0, thirst, hunger);
            let n = needs.as_ref().unwrap();
            let min = (ms - frames[0].0) as f64 / 60_000.0;
            let v = view(n);
            let up = v.map_or([false; 2], |v| [v.thirst.is_some(), v.hunger.is_some()]);
            if up != last {
                println!("{min:.2} min: {v:?}");
                last = up;
            }
        }
    }
}
