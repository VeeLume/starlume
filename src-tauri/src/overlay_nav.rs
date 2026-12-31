//! The overlay's navigation layer: the way to the point picked on the Map,
//! while one flies there. Turn, distance and arrival, the height that gets one
//! there the soonest, when to brake, the ground ahead, and the way down. Without a target it
//! is the height over the thick air, while one travels lower than that.
//!
//! **Gate.** The overlay's switch, this layer's or that of a warning told
//! from it ("Brake", "Go down"), and the telemetry's own opt-in: without the stream nothing says where the ship is. Local reads
//! only, no network.
//!
//! **Cost.** Nothing runs of its own: the telemetry's frames drive it
//! ([`on_frame`]), at most every [`EVERY`], and only with the overlay in
//! sight and a target set, or in navigation mode. The planet's ground (some
//! hundred MB) is read once the ship is on the target's body, and let go with
//! the target, the stream or the layer; without a target nothing needs it.

use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use svc_data::ships::AirDensity;
use svc_maps::Terrain;
use svc_nav::{Ahead, Approach, Height, Stop, Tracker, Way};
use svc_telemetry::{FlightMode, Frame, QuantumState};
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::data::{cooked_for, install_for, release_if_hidden};
use crate::overlay::{Showing, showing};

pub(crate) const LAYER: &str = "nav";
const EVENT: &str = "overlay:nav";
/// The plate changes no more often than this.
const EVERY: Duration = Duration::from_millis(200);
/// Slower than this a ship travels nowhere, m/s.
const HOVERS: f32 = 30.0;
/// Landed this near the target one is there, m.
const THERE: f64 = 3_000.0;

/// What the plate leaves out
/// ([`AppSettings::overlay_nav`](crate::settings::AppSettings::overlay_nav)).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayNavSettings {
    /// `arrival`, `height`, `sure`, `approach`, `ground`. Default: none, so that a part
    /// that comes later is there.
    pub hidden: Vec<String>,
}

/// The way to the target, as the plate shows it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayNavView {
    /// What the target is called; `None` without one.
    pub name: Option<String>,
    /// `None` while nothing says where the ship is, or on another body.
    pub way: Option<Way>,
    /// `None` too for a ship whose brakes are not known.
    pub stop: Option<Stop>,
    /// `None` too until the ground is read, and over a body without.
    pub ahead: Option<Ahead>,
    /// The height to travel at; `None` where the air slows nothing.
    pub height: Option<Height>,
    /// The way down to the target; `None` too until the ground is read, and
    /// flying elsewhere.
    pub approach: Option<Approach>,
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
    /// The ship and what slows it.
    ship: Option<(String, Option<svc_nav::Ship>)>,
    /// The body one is wanted on, and whether its ground is too; then what
    /// was read of it.
    want: Option<(String, bool)>,
    body: Option<((String, bool), Body)>,
    shown: Option<OverlayNavView>,
}

/// What there is to know about a planet or moon one flies over.
#[derive(Clone, Default)]
struct Body {
    ground: Option<Arc<Terrain>>,
    air: Option<AirDensity>,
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
        // Two of the warnings are told from the way to the target too.
        let warns = s.flight_warning("brake") || s.flight_warning("down");
        s.telemetry_enabled && (s.overlay_layer(LAYER) || warns)
    };
    state().on = on;
    if !on {
        stop(app);
    }
}

/// Nothing to show any more, and nothing held for it.
pub(crate) fn stop(app: &AppHandle) {
    {
        let mut state = state();
        (state.want, state.body) = (None, None);
    }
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

/// How high the ship flies, m, and the air there, while it travels: in
/// navigation mode near a body, and not hovering.
fn travels(frame: &Frame) -> Option<(f64, f64)> {
    let vehicle = frame.vehicle.as_ref()?;
    let jumps = (vehicle.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling);
    let flight = vehicle.flight.as_ref().filter(|f| !f.landed)?;
    if vehicle.master_mode.as_ref()?.mode != FlightMode::Navigation || jumps {
        return None;
    }
    let i = &flight.instruments;
    if i.speed < HOVERS {
        return None;
    }
    Some((f64::from(i.altitude?), f64::from(i.atmospheric_density)))
}

/// A frame of the stream went into the tracker; `over` is the planet or moon
/// one is at.
pub(crate) fn on_frame(app: &AppHandle, frame: &Frame, over: Option<String>) {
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
    let target = body.is_some();
    let there = !target || here == body;
    let travels = travels(frame).filter(|_| !target);
    let body = body.or(over.filter(|_| travels.is_some()));
    let ship = frame.vehicle.as_ref().map(|v| v.class_name.as_str());
    let (Some(body), Some(ship)) = (body, ship) else {
        // Nowhere to go to and not travelling, or on foot.
        return show(app, None);
    };
    let (brakes, over) = {
        let mut state = state();
        let for_ship = state.ship.as_ref().filter(|s| s.0 == ship);
        let key = (body, target);
        let for_body = state.body.as_ref().filter(|b| b.0 == key);
        let brakes = for_ship.and_then(|s| s.1);
        let over = for_body.map(|b| b.1.clone()).unwrap_or_default();
        let want = (for_ship.is_none(), there && for_body.is_none());
        if want != (false, false) && !state.reading {
            state.reading = true;
            let ship = want.0.then(|| ship.to_owned());
            let body = want.1.then(|| key.clone());
            tauri::async_runtime::spawn(read(app.clone(), ship, body));
        }
        state.looking = true;
        state.want = Some(key);
        (brakes, over)
    };
    let app = app.clone();
    // The ground's heights take some milliseconds: not on the stream's task.
    tauri::async_runtime::spawn_blocking(move || {
        let view = match travels {
            Some(at) => cruise(at, brakes.as_ref(), &over),
            None => crate::nav::read(|t| view_of(t, brakes.as_ref(), &over)),
        };
        let on = {
            let mut state = state();
            state.looking = false;
            state.on
        };
        show(&app, view.filter(|_| on));
    });
}

/// The plate without a target: only the height, while the ship is lower.
fn cruise(
    (altitude, here): (f64, f64),
    ship: Option<&svc_nav::Ship>,
    over: &Body,
) -> Option<OverlayNavView> {
    let air = over.air?;
    let height = svc_nav::cruise(ship?, altitude, here, Some(&|high| air.at(high)))?;
    Some(OverlayNavView {
        name: None,
        way: None,
        stop: None,
        ahead: None,
        height: Some(height),
        approach: None,
        sure: None,
        elsewhere: false,
    })
}

fn view_of(
    tracker: &mut Tracker,
    brakes: Option<&svc_nav::Ship>,
    over: &Body,
) -> Option<OverlayNavView> {
    let ground = over.ground.as_deref();
    if let Some(ground) = ground {
        tracker.settle(&|p| ground.height(p));
    }
    let target = tracker.target()?.clone();
    let here = tracker.state();
    let way = tracker.way();
    let near = |w: &Way| w.distance < THERE;
    let air = over.air.map(|a| move |high: f64| a.at(high));
    let air = air.as_ref().map(|f| f as &dyn Fn(f64) -> f64);
    if here.as_ref().is_some_and(|h| h.landed) && way.as_ref().is_some_and(near) {
        return None;
    }
    let approach =
        (ground.zip(brakes)).and_then(|(g, b)| tracker.approach(b, air, &|p| g.height(p)));
    let high = ground.map(|g| move |p| g.height(p));
    let high = high.as_ref().map(|f| f as &dyn Fn([f64; 3]) -> f64);
    Some(OverlayNavView {
        name: Some(target.name),
        way,
        stop: brakes.and_then(|b| tracker.stop(b, air)),
        ahead: (ground.filter(|_| way.is_some())).and_then(|g| tracker.ahead(&|p| g.height(p))),
        height: brakes.and_then(|b| tracker.travel(b, air, high)),
        approach,
        sure: here.as_ref().map(|h| h.sure),
        elsewhere: here.is_some_and(|h| h.body != target.body),
    })
}

/// Read what the game data says about the ship and the body, with its ground
/// where that is wanted. What it does not have is not asked for again.
async fn read(app: AppHandle, ship: Option<String>, body: Option<(String, bool)>) {
    let mut found = (None, Body::default());
    if let Some(channel) = crate::session_names::default_channel(&app).await
        && let Ok(install) = install_for(&app, &channel).await
        && let Ok(cooked) = cooked_for(&app, &channel).await
    {
        let data = app.state::<AppState>().data.clone();
        let (ship, body) = (ship.clone(), body.clone());
        found = tauri::async_runtime::spawn_blocking(move || {
            let brakes = ship.and_then(|s| crate::nav::ship(&cooked, &s));
            let air = body.as_ref().and_then(|b| cooked.star_air(&b.0));
            let ground = body.filter(|b| b.1).and_then(|(b, _)| {
                let of = cooked.star_body(&b)?;
                (data.terrain_aside(&install, of))
                    .inspect_err(|e| tracing::warn!("overlay: no ground ahead: {e:#}"))
                    .ok()?
            });
            (brakes, Body { ground, air })
        })
        .await
        .unwrap_or_default();
        release_if_hidden(&app);
    }
    let mut state = state();
    state.reading = false;
    if let Some(ship) = ship {
        state.ship = Some((ship, found.0));
    }
    // Flown somewhere else meanwhile, or switched off: nobody needs it.
    if state.on && body.is_some() && body == state.want {
        state.body = body.map(|b| (b, found.1));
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
        let (ship, over) = (svc_nav::Ship::default(), Body::default());
        let mut t = Tracker::default();
        assert_eq!(view_of(&mut t, Some(&ship), &over), None);
        t.fly_to(Some(target("moon")));
        let view = view_of(&mut t, Some(&ship), &over).unwrap();
        assert_eq!(
            (view.name.as_deref(), view.way, view.sure),
            (Some("Spot"), None, None)
        );
        assert!(!view.elsewhere);
        let moon = Ground {
            id: "moon".into(),
            radius: 300_000.0,
        };
        t.here(&moon, [0.0, 300_000.0, 0.0]);
        let view = view_of(&mut t, None, &over).unwrap();
        assert!(view.way.unwrap().distance > 470_000.0);
        t.fly_to(Some(target("other")));
        let view = view_of(&mut t, None, &over).unwrap();
        assert!(view.elsewhere && view.way.is_none());
    }

    /// The heights for real ships over real bodies, and with the frame of a
    /// recorded flight (`STARLUME_CAPTURE`) those for targets so far away.
    #[test]
    #[ignore = "needs STARLUME_REAL_P4K and STARLUME_REAL_CACHE"]
    fn real_heights() {
        let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: env("STARLUME_REAL_P4K").into(),
            build_id: "None".into(),
            version: env("STARLUME_REAL_VERSION"),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        let cooked = service.load(&install, |_| {}).expect("read the game data");
        let index = cooked.star_map();
        let ships = [
            "RSI_Hermes",
            "RSI_Constellation_Mk5_Centaurus",
            "DRAK_Golem_OX",
            "RSI_Galaxy",
            "MISC_Hull_B",
            "ORIG_m60",
            "RSI_Meteor",
        ]
        .map(|class| (class, crate::nav::ship(&cooked, class).unwrap()));
        println!("{ships:?}");
        let frame = frame().map(|f| f.1);
        for body in index.map.systems.iter().flat_map(|s| &s.bodies) {
            let Some(air) = cooked.star_air(&body.id) else {
                continue;
            };
            let at = |high: f64| air.at(high);
            let ground = Ground {
                id: body.id.clone(),
                radius: body.radius * 1000.0,
            };
            print!("{} ({:.3} kg/m³)", body.name, at(0.0));
            for (name, ship) in &ships {
                let high = svc_nav::cruise(ship, 0.0, at(0.0), Some(&at)).map(|h| h.high);
                assert!(high.is_none_or(|h| (500.0..100_000.0).contains(&h)));
                print!(" | {} {high:?}", &name[5..]);
            }
            println!();
            let Some(frame) = &frame else { continue };
            for km in [10.0, 30.0, 100.0, 300.0] {
                let mut said = Vec::new();
                for (_, ship) in &ships {
                    let mut t = Tracker::default();
                    let r = ground.radius;
                    let far = f64::min(km * 1000.0 / r, 3.0);
                    let mut target = target(&body.id);
                    target.at = [r * far.cos(), r * far.sin(), 0.0];
                    t.fly_to(Some(target));
                    let mut frame = frame.clone();
                    let i = &mut frame.vehicle.as_mut().unwrap().flight.as_mut().unwrap();
                    i.instruments.altitude = Some(500.0);
                    i.instruments.speed = 100.0;
                    i.instruments.vertical_speed = 0.0;
                    i.instruments.atmospheric_density = at(500.0) as f32;
                    t.frame(1_000, &frame);
                    t.here(&ground, [r + 500.0, 0.0, 0.0]);
                    let start = std::time::Instant::now();
                    let high = t.travel(ship, Some(&at), None);
                    said.push((high.map(|h| (h.high, h.go)), start.elapsed().as_millis()));
                }
                println!("   {km} km: {said:?}");
            }
        }
    }

    /// The first frame of a capture with a ship flying near a body.
    fn frame() -> Option<(i64, Frame)> {
        let file = std::env::var_os("STARLUME_CAPTURE")?;
        let frames = svc_telemetry::capture::read(std::path::Path::new(&file)).ok()?;
        frames.into_iter().find(|(_, f)| travels(f).is_some())
    }

    /// What it says minute by minute along a recorded flight without a
    /// target (`STARLUME_CAPTURE`).
    #[test]
    #[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE and STARLUME_CAPTURE"]
    fn a_recorded_flight_is_told_the_height() {
        let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: env("STARLUME_REAL_P4K").into(),
            build_id: "None".into(),
            version: env("STARLUME_REAL_VERSION"),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        let cooked = service.load(&install, |_| {}).expect("read the game data");
        let names = crate::nav::names_of(&cooked);
        let file = env("STARLUME_CAPTURE");
        let frames = svc_telemetry::capture::read(std::path::Path::new(&file)).unwrap();
        let (mut minute, mut said) = (-1, 0);
        for (ms, frame) in &frames {
            let now = (ms - frames[0].0) / 60_000;
            let Some(at) = travels(frame).filter(|_| now > minute) else {
                continue;
            };
            minute = now;
            let body = names.body(frame);
            let over = Body {
                ground: None,
                air: body.as_ref().and_then(|b| cooked.star_air(b)),
            };
            let ship = crate::nav::ship(&cooked, &frame.vehicle.as_ref().unwrap().class_name);
            let view = cruise(at, ship.as_ref(), &over);
            said += usize::from(view.is_some());
            println!("{now} min at {at:?}: {:?}", view.map(|v| v.height));
        }
        assert!(said > 0);
    }

    /// So far on (radians) from a point of a body that way (degrees).
    fn stepped(at: [f64; 3], bearing: f64, far: f64) -> [f64; 3] {
        let r = at.iter().map(|x| x * x).sum::<f64>().sqrt();
        let [x, y, z] = at.map(|x| x / r);
        let flat = x.hypot(y);
        let (east, north) = (
            [-y / flat, x / flat, 0.0],
            [-z * x / flat, -z * y / flat, flat],
        );
        let (sin, cos) = bearing.to_radians().sin_cos();
        let up = [x, y, z];
        std::array::from_fn(|i| {
            r * (up[i] * far.cos() + (north[i] * cos + east[i] * sin) * far.sin())
        })
    }

    /// The way down along a recorded flight that ends on the ground
    /// (`STARLUME_CAPTURE`). The recording has no position: the way is laid
    /// back from the landing, by speed and heading, over the body's real
    /// ground, to a spot as high as the one landed on.
    #[test]
    #[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE and STARLUME_CAPTURE"]
    fn a_recorded_flight_is_led_down() {
        let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: env("STARLUME_REAL_P4K").into(),
            build_id: "None".into(),
            version: env("STARLUME_REAL_VERSION"),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        let cooked = service.load(&install, |_| {}).expect("read the game data");
        let names = crate::nav::names_of(&cooked);
        let file = env("STARLUME_CAPTURE");
        let frames = svc_telemetry::capture::read(std::path::Path::new(&file)).unwrap();
        let flight = |f: &Frame| f.vehicle.as_ref().and_then(|v| v.flight.clone());
        let landed = |f: &Frame| flight(f).is_some_and(|f| f.landed);
        let end = (1..frames.len())
            .rfind(|n| landed(&frames[*n].1) && !landed(&frames[*n - 1].1))
            .expect("a landing");
        let id = names.body(&frames[end].1).expect("over a body");
        let body = cooked.star_body(&id).unwrap();
        let radius = (cooked.star_map().map.systems.iter())
            .flat_map(|s| &s.bodies)
            .find(|b| b.id == id)
            .map(|b| b.radius * 1000.0)
            .unwrap();
        let ground = service.terrain_aside(&install, body).unwrap().unwrap();
        let high = f64::from(
            flight(&frames[end].1)
                .unwrap()
                .instruments
                .altitude
                .unwrap(),
        );
        let spot = (0..200_000)
            .map(|n| {
                let (lat, lon) = (0.4 * f64::from(n % 401) / 401.0, f64::from(n) * 3e-5);
                [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()].map(|x| x * radius)
            })
            .find(|p| (ground.height(*p) - high + 8.0).abs() < 2.0)
            .expect("ground as high");
        // Back from there, as far as the recording has the height.
        let mut way = Vec::new();
        let mut at = spot;
        for n in (1..=end).rev() {
            let Some(i) = flight(&frames[n].1).map(|f| f.instruments) else {
                break;
            };
            let (Some(altitude), dt) = (i.altitude, frames[n].0 - frames[n - 1].0) else {
                break;
            };
            if dt > 5_000 {
                break;
            }
            let altitude = f64::from(altitude);
            way.push((n, at, altitude));
            let level = (f64::from(i.speed).powi(2) - f64::from(i.vertical_speed).powi(2)).max(0.0);
            let far = level.sqrt() * dt as f64 / 1000.0 / (radius + altitude);
            at = stepped(at, f64::from(i.heading.unwrap_or(0.0)) + 180.0, far);
        }
        let mut t = Tracker::default();
        t.fly_to(Some(Target {
            at: spot,
            ..target(&id)
        }));
        let over = Body {
            ground: Some(ground),
            air: cooked.star_air(&id),
        };
        let class = &frames[end].1.vehicle.as_ref().unwrap().class_name;
        let ship = crate::nav::ship(&cooked, class).unwrap();
        println!(
            "{class} {ship:?}, down to {high:.0} m on {}",
            body.short_id()
        );
        let of = Ground { id, radius };
        let (mut last, mut said, mut longest) = (i64::MIN, 0, Duration::ZERO);
        for (n, at, altitude) in way.iter().rev() {
            let (ms, frame) = &frames[*n];
            t.frame(*ms, frame);
            let up = (radius + altitude) / radius;
            t.here(&of, at.map(|x| x * up));
            if last != i64::MIN && ms - last < 200 {
                continue;
            }
            last = *ms;
            let start = Instant::now();
            let view = view_of(&mut t, Some(&ship), &over);
            longest = longest.max(start.elapsed());
            let Some(view) = view else { continue };
            said += 1;
            if said % 25 != 1 {
                continue;
            }
            let far = view.way.as_ref().map(|w| w.distance / 1000.0);
            let left = (frames[end].0 - ms) / 1000;
            let height = view.height.map(|h| (h.high, h.go));
            println!(
                "-{left} s, {altitude:.0} m up, {far:.1?} km: {height:?}, {:?}",
                {
                    view.approach.map(|a| {
                        let whole = |x: Option<f64>| x.map(f64::round);
                        let rounded = [a.in_s, a.angle, a.flown, a.speed].map(whole);
                        format!(
                            "{:?} in/angle/flown/speed {rounded:?} fast {} over {:.0}",
                            a.phase, a.fast, a.over
                        )
                    })
                }
            );
        }
        println!("{said} looks, the longest {longest:?}");
        assert!(said > 0);
    }

    #[test]
    fn old_settings_show_every_part() {
        let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
        assert!(old.overlay_nav.hidden.is_empty());
        assert!(!old.overlay_layers.iter().any(|l| l == LAYER));
    }
}
