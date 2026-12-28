//! The overlay's navigation layer: the way to the point picked on the Map,
//! while one flies there. Turn, distance and arrival, when to brake, and the
//! ground ahead.
//!
//! **Gate.** The overlay's switch, this layer's, and the telemetry's own
//! opt-in: without the stream nothing says where the ship is. Local reads
//! only, no network.
//!
//! **Cost.** Nothing runs of its own: the telemetry's frames drive it
//! ([`on_frame`]), at most every [`EVERY`], and only with a target set and
//! the overlay in sight. The planet's ground (some hundred MB) is read once
//! the ship is on the target's body, and let go with the target, the stream
//! or the layer.

use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use svc_maps::Terrain;
use svc_nav::{Ahead, Stop, Tracker, Way};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::data::{cooked_for, install_for, release_if_hidden};
use crate::overlay::{Showing, showing};

pub(crate) const LAYER: &str = "nav";
const EVENT: &str = "overlay:nav";
/// The plate changes no more often than this.
const EVERY: Duration = Duration::from_millis(200);
/// Landed this near the target one is there, m.
const THERE: f64 = 3_000.0;

/// What the plate shows besides turn and distance
/// ([`AppSettings::overlay_nav`](crate::settings::AppSettings::overlay_nav)).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayNavSettings {
    /// `arrival`, `brake`, `ground`. Default: all.
    pub facts: Vec<String>,
}

impl Default for OverlayNavSettings {
    fn default() -> Self {
        Self {
            facts: ["arrival", "brake", "ground"].map(String::from).to_vec(),
        }
    }
}

/// The way to the target, as the plate shows it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayNavView {
    /// What the target is called.
    pub name: String,
    /// `None` while nothing says where the ship is, or on another body.
    pub way: Option<Way>,
    /// `None` too for a ship whose brakes are not known.
    pub stop: Option<Stop>,
    /// `None` too until the ground is read, and over a body without.
    pub ahead: Option<Ahead>,
    /// How far off the position may be, m.
    pub sure: Option<f64>,
    /// The ship is on another planet or moon.
    pub elsewhere: bool,
}

#[derive(Default)]
struct Layer {
    on: bool,
    last: Option<Instant>,
    /// The plate is being worked out, or the game data read.
    looking: bool,
    reading: bool,
    /// The ship and how hard it brakes, m/s².
    ship: Option<(String, Option<f64>)>,
    /// The target's body and its ground.
    ground: Option<(String, Option<Arc<Terrain>>)>,
    shown: Option<OverlayNavView>,
}

static STATE: LazyLock<Mutex<Layer>> = LazyLock::new(Mutex::default);

fn state() -> std::sync::MutexGuard<'static, Layer> {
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

/// Nothing to show any more, and nothing held for it.
pub(crate) fn stop(app: &AppHandle) {
    state().ground = None;
    show(app, None);
}

fn show(app: &AppHandle, view: Option<OverlayNavView>) {
    let mut state = state();
    if state.shown == view {
        return;
    }
    state.shown.clone_from(&view);
    drop(state);
    let _ = app.emit(EVENT, view);
}

/// The plate as it is now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_nav_state() -> Option<OverlayNavView> {
    state().shown.clone()
}

/// A frame of the stream went into the tracker; `ship` is the vehicle one is
/// in, by its class name.
pub(crate) fn on_frame(app: &AppHandle, ship: Option<&str>) {
    {
        let mut state = state();
        if !state.on || state.looking || state.last.is_some_and(|l| l.elapsed() < EVERY) {
            return;
        }
        state.last = Some(Instant::now());
    }
    if !matches!(showing(), Showing::Game | Showing::Debug) {
        return;
    }
    let (body, here) = crate::nav::read(|t| {
        let body = t.target().map(|t| t.body.clone());
        (body, t.state().map(|h| h.body))
    });
    let (Some(body), Some(ship)) = (body, ship) else {
        // Nowhere to go to, or on foot.
        return show(app, None);
    };
    let there = here.as_ref() == Some(&body);
    let (brakes, ground) = {
        let mut state = state();
        let for_ship = state.ship.as_ref().filter(|s| s.0 == ship);
        let for_body = state.ground.as_ref().filter(|g| g.0 == body);
        let brakes = for_ship.and_then(|s| s.1);
        let ground = for_body.and_then(|g| g.1.clone());
        let want = (for_ship.is_none(), there && for_body.is_none());
        if want != (false, false) && !state.reading {
            state.reading = true;
            let ship = want.0.then(|| ship.to_owned());
            let body = want.1.then(|| body.clone());
            tauri::async_runtime::spawn(read(app.clone(), ship, body));
        }
        state.looking = true;
        (brakes, ground)
    };
    let app = app.clone();
    // The ground's heights take some milliseconds: not on the stream's task.
    tauri::async_runtime::spawn_blocking(move || {
        let (view, here) = crate::nav::read(|t| (view_of(t, brakes, ground.as_deref()), t.state()));
        let ahead = view.as_ref().and_then(|v| v.ahead.as_ref());
        crate::pull_up::ahead(
            (ahead.zip(here)).is_some_and(|(a, h)| svc_nav::into_it(a, h.speed, h.sure, brakes)),
        );
        let on = {
            let mut state = state();
            state.looking = false;
            state.on
        };
        show(&app, view.filter(|_| on));
    });
}

fn view_of(
    tracker: &mut Tracker,
    brakes: Option<f64>,
    ground: Option<&Terrain>,
) -> Option<OverlayNavView> {
    let target = tracker.target()?.clone();
    let here = tracker.state();
    let way = tracker.way();
    let near = |w: &Way| w.distance < THERE;
    if here.as_ref().is_some_and(|h| h.landed) && way.as_ref().is_some_and(near) {
        return None;
    }
    Some(OverlayNavView {
        name: target.name,
        way,
        stop: brakes.and_then(|b| tracker.stop(b)),
        ahead: (ground.filter(|_| way.is_some())).and_then(|g| tracker.ahead(&|p| g.height(p))),
        sure: here.as_ref().map(|h| h.sure),
        elsewhere: here.is_some_and(|h| h.body != target.body),
    })
}

/// Read what the game data says about the ship and the body's ground. What
/// it does not have is not asked for again.
async fn read(app: AppHandle, ship: Option<String>, body: Option<String>) {
    let mut found = (None, None);
    if let Some(channel) = crate::session_names::default_channel(&app).await
        && let Ok(install) = install_for(&app, &channel).await
        && let Ok(cooked) = cooked_for(&app, &channel).await
    {
        let data = app.state::<AppState>().data.clone();
        let (ship, body) = (ship.clone(), body.clone());
        found = tauri::async_runtime::spawn_blocking(move || {
            let brakes = ship.and_then(|s| mod_ships::brakes(&cooked, &s));
            let ground = body.and_then(|b| {
                let of = cooked.star_body(&b)?;
                (data.terrain_aside(&install, of))
                    .inspect_err(|e| tracing::warn!("overlay: no ground ahead: {e:#}"))
                    .ok()?
            });
            (brakes, ground)
        })
        .await
        .unwrap_or_default();
        release_if_hidden(&app);
    }
    let target = crate::nav::read(|t| t.target().map(|t| t.body.clone()));
    let mut state = state();
    state.reading = false;
    if let Some(ship) = ship {
        state.ship = Some((ship, found.0));
    }
    // Flown somewhere else meanwhile, or switched off: nobody needs it.
    if state.on && body.is_some() && body == target {
        state.ground = body.map(|b| (b, found.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svc_nav::{Ground, Target};

    fn target(body: &str) -> Target {
        Target {
            body: body.into(),
            at: [300_000.0, 0.0, 0.0],
            place: None,
            name: "Spot".into(),
        }
    }

    #[test]
    fn the_plate_says_what_is_known() {
        let mut t = Tracker::default();
        assert_eq!(view_of(&mut t, Some(9.0), None), None);
        t.fly_to(Some(target("moon")));
        let view = view_of(&mut t, Some(9.0), None).unwrap();
        assert_eq!(
            (view.name.as_str(), view.way, view.sure),
            ("Spot", None, None)
        );
        assert!(!view.elsewhere);
        let moon = Ground {
            id: "moon".into(),
            radius: 300_000.0,
        };
        t.here(&moon, [0.0, 300_000.0, 0.0]);
        let view = view_of(&mut t, None, None).unwrap();
        assert!(view.way.unwrap().distance > 470_000.0);
        t.fly_to(Some(target("other")));
        let view = view_of(&mut t, None, None).unwrap();
        assert!(view.elsewhere && view.way.is_none());
    }

    #[test]
    fn old_settings_show_every_part() {
        let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.overlay_nav.facts, ["arrival", "brake", "ground"]);
        assert!(!old.overlay_layers.iter().any(|l| l == LAYER));
    }
}
