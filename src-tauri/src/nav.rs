//! Where the ship is, for the Map: the game's telemetry into `svc-nav`'s
//! tracker, and out of it to the page.
//!
//! **Gate.** The telemetry's own opt-in (`telemetry_enabled`); without it
//! nothing arrives here and nothing is held. The trail ([`star_trail`]) is
//! the Session Log's, with that module's gates. The game's own position
//! display is read off the screen only with its own opt-in on top
//! (`nav_display.rs`).
//!
//! **Cost.** A few sums per telemetry frame. The page asks for the state
//! while the map is open ([`nav_state`]); nothing is announced per frame.
//! The overlay's navigation layer (`overlay_nav.rs`) reads the same tracker.
//! Where the places are is read from the game data once per stream, and
//! dropped with it.
//!
//! The ways flown are kept in `flown.json`, the newest [`KEEP`] of them; what
//! a ship's quantum drive burnt on its last long jump in `drives.json`.
//!
//! What the numbers of a game server stand for is learned here too, from the
//! Game.log and the telemetry together (`svc_nav::Numbers`), and kept in
//! `destinations.json`. The log's part needs that opt-in, not the telemetry's.
//! What a ship's drive burns per Gm, which tells how far a course goes, is in
//! `burns.json`; what was seen of the drive itself, which tells how long a
//! course takes (`svc_nav::Drives`), in `fitted.json`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, Once};

use serde::{Deserialize, Serialize};
use svc_data::CookedData;
use svc_data::names::AreaKind;
use svc_log::{LogEvent, LogEventKind, WatchSignal};
use svc_nav::{
    CourseTrip, Drive, Drives, Flown, Ground, Here, InSpace, Known, Numbers, Place, Places, Routes,
    Seen, Shard, Space, Spot, Target, Tracker, Way, is_number,
};
use tauri::{AppHandle, Manager};

use crate::data::{cooked_for, release_if_hidden};
use crate::error::AppError;

/// So many ways flown are kept,
const KEEP: usize = 200;
/// m/s² per G.
const G: f64 = 9.806_65;
/// each with about so many points.
const POINTS: usize = 400;
/// Higher or lower than this over the body's radius it is a place in orbit, m.
const GROUND: f64 = 8_000.0;

/// What the game's names for places mean, in small letters.
#[derive(Default)]
pub(crate) struct Names {
    /// Those on the ground of a planet or moon.
    spots: HashMap<String, Spot>,
    /// The planets and moons themselves, by their star map entries.
    bodies: HashMap<String, String>,
    /// All of them, and where they are in their systems.
    places: Places,
    /// The places by the log's numbers for their areas,
    areas: HashMap<u32, String>,
    /// and the numbers of what places only lie in.
    regions: HashSet<u32>,
}

impl Names {
    /// The innermost planet or moon one is at, position known or not.
    pub(crate) fn body(&self, frame: &svc_telemetry::Frame) -> Option<String> {
        let at = frame.actor.as_ref()?.location.as_ref()?;
        let mut inside = at.hierarchy.iter().rev();
        inside.find_map(|p| self.bodies.get(&p.id.to_ascii_lowercase()).cloned())
    }

    /// The star map entry of what a server's number stands for.
    fn entry<'a>(&'a self, known: &'a Known) -> Option<&'a str> {
        match known {
            Known::Far(entry) => Some(entry),
            Known::Named(name) => {
                let place = self.places.get(&svc_data::names::record_of(name))?;
                Some(&place.id)
            }
            // One nobody knows may be the place itself: what comes after it
            // is then somewhere else.
            Known::Near(areas) => {
                let first = areas.iter().find(|a| !self.regions.contains(a))?;
                self.areas.get(first).map(String::as_str)
            }
        }
    }
}

pub(crate) fn names_of(cooked: &CookedData) -> Names {
    let index = cooked.star_map();
    let systems = &index.map.systems;
    let grounds: HashMap<&str, Ground> = (systems.iter().flat_map(|s| &s.bodies))
        .map(|body| {
            let ground = Ground {
                id: body.id.clone(),
                radius: body.radius * 1000.0,
            };
            (body.id.as_str(), ground)
        })
        .collect();
    let spots: HashMap<&str, Spot> = (systems.iter().flat_map(|s| &s.places))
        .filter_map(|place| {
            let ground = grounds.get(place.at.as_deref()?)?;
            let at = place.offset?.map(|km| km * 1000.0);
            let high = at.iter().map(|x| x * x).sum::<f64>().sqrt() - ground.radius;
            let spot = Spot {
                id: place.id.clone(),
                ground: ground.clone(),
                at,
                arrival: cooked.star_arrival(&place.id),
            };
            (high.abs() < GROUND).then_some((place.id.as_str(), spot))
        })
        .collect();
    let mut names = Names::default();
    let all = (systems.iter()).flat_map(|s| {
        let bodies = (s.bodies.iter()).map(|b| (&b.id, b.position, &b.moon_of, true));
        let places = (s.places.iter()).map(|p| (&p.id, p.position, &p.at, false));
        bodies.chain(places).map(|(id, at, up, body)| Place {
            id: id.clone(),
            system: s.name.clone(),
            at,
            point: index.point_of(id),
            up: up.clone(),
            body,
        })
    });
    let told = cooked.star_names(&index);
    names.places = Places::new(all.collect(), told.clone());
    names.areas = cooked.star_areas(&index);
    names.regions = (cooked.areas().into_iter())
        .filter(|(_, guid)| matches!(cooked.area_kind(guid), Some(AreaKind::Region)))
        .map(|(area, _)| area)
        .collect();
    for (name, place) in told {
        if let Some(spot) = spots.get(place.as_str()) {
            names.spots.insert(name, spot.clone());
        } else if grounds.contains_key(place.as_str()) {
            names.bodies.insert(name, place);
        }
    }
    names
}

#[derive(Default)]
struct Nav {
    tracker: Tracker,
    space: Space,
    numbers: Numbers,
    routes: Routes,
    drives: Drives,
    course: Option<Course>,
    /// The landing pad a ship needs, by its class name.
    pads: HashMap<String, String>,
    /// The ship whose drive is being looked up.
    asking: bool,
    /// Counts the streams: what was read for one is not for the next.
    stream: u32,
    /// What the game calls the innermost place one is in.
    place: Option<String>,
    names: Option<Names>,
    reading: bool,
}

/// A jump so short was broken off as it began: the course is still set. Gm.
const BROKEN_OFF: f64 = 0.001;

/// The course that was set last and not flown yet.
struct Course {
    ship: String,
    to: String,
    /// In millionths of an SCU.
    fuel: f64,
}

static NAV: LazyLock<Mutex<Nav>> = LazyLock::new(Mutex::default);

impl Nav {
    fn enter(&mut self) {
        if let (Some(names), Some(place)) = (&self.names, &self.place) {
            let spot = names.spots.get(&place.to_ascii_lowercase()).cloned();
            self.tracker.entered(spot);
        }
    }

    /// A line of the log; `replay`: an old one.
    fn note(&mut self, event: &LogEvent, replay: bool) {
        let Ok(at) = chrono::DateTime::parse_from_rfc3339(&event.ts) else {
            return;
        };
        let (at, numbers) = (at.timestamp_millis(), &mut self.numbers);
        match &event.event {
            LogEventKind::ShardJoined { shard } => numbers.joined(at, shard),
            LogEventKind::BodyLoaded { entity, body } => numbers.body(entity, body),
            LogEventKind::QuantumTargetSelected {
                vehicle_class,
                destination,
            } => {
                numbers.course(at, destination, vehicle_class.as_deref());
                self.course = None;
            }
            // Of an old one nobody knows where the ship was then.
            LogEventKind::QuantumFuelEstimated {
                vehicle_class: Some(ship),
                destination,
                fuel,
            } if !replay => {
                if is_number(destination) {
                    self.routes.route(&self.space, ship, destination, *fuel);
                    self.reckon();
                }
                // A crew's other ships get the course too.
                if self.space.ship() == ship && self.space.state().jump.is_none() {
                    self.course = Some(Course {
                        ship: ship.clone(),
                        to: destination.clone(),
                        fuel: *fuel,
                    });
                }
            }
            LogEventKind::QuantumArrived { vehicle_class } => {
                self.course = None;
                numbers.arrived(at, vehicle_class.as_deref());
                self.reckon();
            }
            LogEventKind::AreaChanged { area, .. } => numbers.area(at, *area),
            _ => {}
        }
    }

    /// Where the last route goes, or, if that is known, what it says about
    /// the drive.
    fn reckon(&mut self) {
        let Some((names, number)) = self.names.as_ref().zip(self.routes.to()) else {
            return;
        };
        let number = number.to_owned();
        if let Some(known @ Known::Named(_)) = self.numbers.get(&number) {
            if let Some(entry) = names.entry(known)
                && let Some((ship, burns)) = self.routes.went_to(&names.places, entry)
            {
                self.drives.burns(&ship, burns);
            }
        } else if let Some(place) = self.routes.place(&names.places) {
            self.numbers.far(&number, &place.id);
        }
    }

    /// The drive says how far its fuel goes, so where a course leads.
    fn drive(&mut self, ms: i64, frame: &svc_telemetry::Frame) {
        self.drives.frame(ms, frame);
        if !self.drives.changed() {
            return;
        }
        let ship = self.space.ship().to_owned();
        let burns = self.drives.drive(&ship).map(|d| d.burns);
        if let Some(times) = burns.and_then(|b| self.routes.fitted(&ship, b)) {
            self.space.fitted(&ship, times);
        }
    }

    /// The course of the ship one flies, until it jumps.
    fn course(&self) -> Option<CourseView> {
        let course = (self.course.as_ref()).filter(|c| c.ship == self.space.ship())?;
        let names = self.names.as_ref();
        let to = names.and_then(|names| {
            if is_number(&course.to) {
                names.entry(self.numbers.bound(&course.ship)?)
            } else {
                let place = names.places.get(&svc_data::names::record_of(&course.to))?;
                Some(&place.id)
            }
        });
        let now = self.space.state();
        let way = (names.zip(to))
            .and_then(|(names, to)| Some((&names.places, names.places.of(to)?)))
            .zip(now.at);
        let legs = |far: f64| match way {
            Some(((places, to), from)) => {
                let at = now.place.as_deref().and_then(|id| places.of(id));
                places.legs(from, at, to, far)
            }
            None => vec![far],
        };
        Some(CourseView {
            to: to.map(str::to_owned),
            trip: self.drives.trip(&course.ship, course.fuel, legs),
        })
    }
}

/// Run `f` on it, and file the ways flown that ended by it.
fn with<T>(f: impl FnOnce(&mut Nav) -> T) -> T {
    let mut nav = NAV.lock().unwrap_or_else(|e| e.into_inner());
    let out = f(&mut nav);
    let flown = nav.tracker.take_flown();
    let burnt = nav.space.take_learned();
    let shards = nav.numbers.take_changed();
    let burns = nav.routes.take_learned();
    let fitted = nav.drives.take_changed();
    drop(nav);
    if let Some(fitted) = fitted {
        std::thread::spawn(move || keep_fitted(&fitted));
    }
    if let Some(burns) = burns {
        std::thread::spawn(move || keep_burns(&burns));
    }
    if let Some(shards) = shards {
        std::thread::spawn(move || keep_shards(&shards));
    }
    if let Some(burnt) = burnt {
        std::thread::spawn(move || keep_drives(&burnt));
    }
    if !flown.is_empty() {
        std::thread::spawn(move || keep(flown));
    }
    out
}

// ── Feeds ───────────────────────────────────────────────────────────────────

/// A frame of the stream, received at `ms`.
pub(crate) fn on_frame(app: &AppHandle, ms: i64, frame: &svc_telemetry::Frame) {
    let place = (frame.actor.as_ref())
        .and_then(|a| a.location.as_ref()?.hierarchy.last())
        .map(|p| p.id.as_str());
    let (read, body, ship) = with(|nav| {
        if place.is_some() && place != nav.place.as_deref() {
            nav.place = place.map(str::to_owned);
            nav.enter();
        }
        let to = (frame.vehicle.as_ref()).and_then(|v| v.quantum.as_ref()?.destination.as_ref());
        if let (Some(names), Some(to)) = (&nav.names, to) {
            // The frame that ends a jump no longer names it.
            let spot = names.spots.get(&to.id.to_ascii_lowercase()).cloned();
            nav.tracker.bound_for(spot);
        }
        nav.tracker.frame(ms, frame);
        nav.numbers.frame(ms, frame);
        if let Some(names) = &nav.names {
            let ship = frame.vehicle.as_ref().map(|v| v.class_name.as_str());
            let goal = (ship.and_then(|ship| nav.numbers.bound(ship))).and_then(|k| names.entry(k));
            nav.space.frame(&names.places, frame, goal);
        }
        nav.drive(ms, frame);
        if (nav.space.state().jump).is_some_and(|j| j.all > BROKEN_OFF) {
            nav.course = None;
        }
        let ship = nav.space.asks().filter(|_| !nav.asking).map(str::to_owned);
        nav.asking |= ship.is_some();
        let read = nav.place.is_some() && nav.names.is_none() && !nav.reading;
        nav.reading |= read;
        let body = nav.names.as_ref().and_then(|names| names.body(frame));
        (read.then_some(nav.stream), body, ship)
    });
    if let Some(stream) = read {
        tauri::async_runtime::spawn(read_spots(app.clone(), stream));
    }
    if let Some(ship) = ship {
        tauri::async_runtime::spawn(read_drive(app.clone(), ship));
    }
    crate::nav_display::on_frame(app, frame.vehicle.is_some());
    crate::overlay_nav::on_frame(app, frame, body);
    crate::pull_up::on_frame(app, ms, frame);
}

/// A signal of the Game.log watcher, on its thread.
pub(crate) fn on_log_signal(signal: &WatchSignal) {
    match signal {
        WatchSignal::Events { events, replay } => {
            read_shards();
            with(|nav| events.iter().for_each(|e| nav.note(e, *replay)));
        }
        _ => with(|nav| nav.numbers.left()),
    }
}

/// What earlier runs learned, before anything is asked or added.
fn read_shards() {
    static READ: Once = Once::new();
    READ.call_once(|| {
        let shards: Vec<Shard> = app_kit::load_json_or_set_aside(&shards_path());
        let burns = app_kit::load_json(&burns_path());
        with(|nav| {
            nav.numbers.remember(shards);
            nav.routes.remember(burns);
        });
    });
}

/// What a server's number stands for, if that was learned. Reads a file the
/// first time.
pub(crate) fn number(number: &str) -> Option<Known> {
    read_shards();
    with(|nav| nav.numbers.get(number).cloned())
}

/// Ask the tracker something (the overlay's navigation layer).
pub(crate) fn read<T>(f: impl FnOnce(&mut Tracker) -> T) -> T {
    with(|nav| f(&mut nav.tracker))
}

/// What slows a ship, by its class name; `None` for one this build has no
/// thrust of. Nose ahead, stock parts, no cargo.
pub(crate) fn ship(cooked: &CookedData, class: &str) -> Option<svc_nav::Ship> {
    let flight = mod_ships::flight(cooked, class)?;
    let push = flight.acceleration.as_ref()?;
    let (engines, up) = (push.backward * G, push.up * G);
    let dense = (flight.thrust_in_air.as_ref()).map_or(1.0, |t| f64::from(t.max_density));
    (engines > 0.0).then(|| svc_nav::Ship {
        engines,
        up,
        ahead: push.forward * G,
        top: f64::from(flight.max_speed),
        combat: f64::from(flight.scm_speed),
        drag: flight.drag(1.0, 1.0),
        left: std::array::from_fn(|n| flight.thrust_share(dense * n as f64 / 8.0)),
        dense,
    })
}

/// What its engines push to each side; stock parts, no cargo.
pub(crate) fn thrust(cooked: &CookedData, class: &str) -> Option<svc_nav::Thrust> {
    let push = mod_ships::flight(cooked, class)?.acceleration?;
    let thrust = svc_nav::Thrust {
        ahead: push.forward * G,
        back: push.backward * G,
        left: push.left * G,
        right: push.right * G,
        up: push.up * G,
        down: push.down * G,
    };
    let least = (thrust.ahead.min(thrust.back).min(thrust.left))
        .min(thrust.right.min(thrust.up).min(thrust.down));
    (least > 0.0).then_some(thrust)
}

/// The landing pad a ship needs, "XS" to "XL", by the lists UEX left on disk.
fn pad_of(app: &AppHandle, cooked: &Arc<CookedData>, class: &str) -> Option<String> {
    let (guid, _) = cooked.ships.by_record_name(class)?;
    let guid = guid.to_string();
    let rows = crate::ships::ship_rows(cooked);
    let names = rows.iter().find(|r| r.guid == guid)?.names();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let snap = app.state::<crate::AppState>().uex.snapshot();
    svc_uex::Index::new(&snap).vehicle(&guid, &names).pad
}

/// The quantum drives a ship can have, by its class name.
fn drives_of(cooked: &CookedData, class: &str) -> Vec<Drive> {
    (mod_ships::quantum_drives(cooked, class).into_iter())
        .map(|d| Drive {
            name: d.name.clone(),
            burns: d.burns,
            spool: d.spool,
            time: Arc::new(move |m| d.time(m)),
        })
        .collect()
}

/// How far the ship's quantum tank takes it, as it is sold, the drives it can
/// have, and its pad.
async fn read_drive(app: AppHandle, ship: String) {
    let cooked = match crate::session_names::default_channel(&app).await {
        Some(channel) => cooked_for(&app, &channel).await.ok(),
        None => None,
    };
    let of = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let range = (cooked.as_ref()).and_then(|c| mod_ships::quantum_range(c, &ship));
        let burns = (cooked.as_ref()).and_then(|c| mod_ships::quantum_burns(c, &ship));
        let drives = (cooked.as_ref()).map_or_else(Vec::new, |c| drives_of(c, &ship));
        with(|nav| {
            nav.asking = false;
            nav.drives.fit(ship.clone(), drives);
            if let Some(burns) = burns {
                nav.routes.stock(ship.clone(), burns);
            }
            nav.space.stock(ship.clone(), range.map(|gm| 1.0 / gm));
        });
        // The list of all ships takes longer.
        if let Some(pad) = cooked.and_then(|c| pad_of(&of, &c, &ship)) {
            with(|nav| nav.pads.insert(ship, pad));
        }
    })
    .await;
    release_if_hidden(&app);
}

/// Which channel runs the stream does not say; the places are the same.
async fn read_spots(app: AppHandle, stream: u32) {
    let cooked = match crate::session_names::default_channel(&app).await {
        Some(channel) => cooked_for(&app, &channel).await.ok(),
        None => None,
    };
    let names = match cooked {
        Some(cooked) => tauri::async_runtime::spawn_blocking(move || names_of(&cooked))
            .await
            .unwrap_or_default(),
        // No game data: not asked for again until the next stream.
        None => Names::default(),
    };
    release_if_hidden(&app);
    let (burnt, fitted) = tauri::async_runtime::spawn_blocking(|| {
        let fitted: HashMap<String, Seen> = app_kit::load_json(&fitted_path());
        (app_kit::load_json(&drives_path()), fitted)
    })
    .await
    .unwrap_or_default();
    with(|nav| {
        nav.space.remember(burnt);
        nav.drives.remember(fitted);
        if nav.stream == stream {
            nav.reading = false;
            nav.names = Some(names);
            nav.enter();
        }
    });
}

/// Without the stream nothing says where the ship goes.
pub(crate) fn on_stream_ended() {
    crate::nav_display::stop();
    crate::pull_up::on_stream_ended();
    with(|nav| {
        nav.tracker.lose();
        nav.tracker.entered(None);
        nav.space.lose();
        nav.course = None;
        nav.stream += 1;
        nav.place = None;
        nav.names = None;
        nav.reading = false;
    });
}

// ── The ways flown ──────────────────────────────────────────────────────────

/// A way flown over the ground, as it is kept and shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FlownView {
    /// The body's star map entry.
    pub body: String,
    /// Unix milliseconds.
    #[specta(type = f64)]
    pub since: i64,
    #[specta(type = f64)]
    pub until: i64,
    /// m from the body's middle.
    #[specta(type = Vec<[f64; 3]>)]
    pub points: Vec<[i32; 3]>,
}

impl From<Flown> for FlownView {
    fn from(f: Flown) -> Self {
        let step = f.points.len().div_ceil(POINTS).max(1);
        let last = f.points.len() - 1;
        let points = (f.points.iter().enumerate())
            .filter(|(i, _)| i % step == 0 || *i == last)
            .map(|(_, p)| p.map(|x| x.round() as i32))
            .collect();
        Self {
            body: f.body,
            since: f.since,
            until: f.until,
            points,
        }
    }
}

static FILE: Mutex<()> = Mutex::new(());

fn flown_path() -> PathBuf {
    app_kit::app_data_root().join("flown.json")
}

fn drives_path() -> PathBuf {
    app_kit::app_data_root().join("drives.json")
}

fn keep_drives(burnt: &HashMap<String, f64>) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = app_kit::save_json(&drives_path(), burnt) {
        tracing::warn!("nav: what the drive burns is not kept: {e}");
    }
}

fn shards_path() -> PathBuf {
    app_kit::app_data_root().join("destinations.json")
}

fn burns_path() -> PathBuf {
    app_kit::app_data_root().join("burns.json")
}

fn keep_burns(burns: &HashMap<String, f64>) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = app_kit::save_json(&burns_path(), burns) {
        tracing::warn!("nav: what the drives burn is not kept: {e}");
    }
}

fn fitted_path() -> PathBuf {
    app_kit::app_data_root().join("fitted.json")
}

fn keep_fitted(fitted: &HashMap<String, Seen>) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = app_kit::save_json(&fitted_path(), fitted) {
        tracing::warn!("nav: what the drives are is not kept: {e}");
    }
}

fn keep_shards(shards: &[Shard]) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = app_kit::save_json(&shards_path(), &shards) {
        tracing::warn!("nav: what the destinations are is not kept: {e}");
    }
}

fn keep(flown: Vec<Flown>) {
    let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
    let path = flown_path();
    let mut all: Vec<FlownView> = app_kit::load_json_or_set_aside(&path);
    all.extend(flown.into_iter().map(FlownView::from));
    let over = all.len().saturating_sub(KEEP);
    all.drain(..over);
    if let Err(e) = app_kit::save_json(&path, &all) {
        tracing::warn!("nav: the way flown is not kept: {e}");
    }
}

// ── IPC ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NavView {
    /// `None` while nothing says where the ship is.
    pub here: Option<Here>,
    pub target: Option<Target>,
    /// `None` without a target, or on another body than it is on.
    pub way: Option<Way>,
    /// Which way flown this is; another number, another way.
    pub track: u32,
    /// Its points from the one asked for on, all of them for another way.
    pub points: Vec<[f64; 3]>,
    /// How far off the position was when a point was last known for certain, m.
    pub missed: Option<f64>,
    /// Where it is among the planets, its jump and its range.
    pub space: InSpace,
    /// The landing pad the ship needs, "XS" to "XL"; `None`: nobody says.
    pub pad: Option<String>,
    /// The course that is set, until the jump begins.
    pub course: Option<CourseView>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct CourseView {
    /// The star map entry it goes to; `None`: nobody knows.
    pub to: Option<String>,
    /// `None` while nothing says which drive it is.
    pub trip: Option<CourseTrip>,
}

/// Where the ship is and what it flew since. The page says which way it has
/// (`track`) and how many of its points (`have`).
#[tauri::command]
#[specta::specta]
pub(crate) fn nav_state(track: u32, have: u32) -> NavView {
    with(|nav| {
        let t = &nav.tracker;
        let (track, points) = t.track(track, have as usize);
        NavView {
            here: t.state(),
            target: t.target().cloned(),
            way: t.way(),
            track,
            points: points.to_vec(),
            missed: t.miss().map(|m| m.off),
            space: nav.space.state(),
            pad: nav.pads.get(nav.space.ship()).cloned(),
            course: nav.course(),
        }
    })
}

/// Fly to a point of a planet or moon; `None`: nowhere any more.
#[tauri::command]
#[specta::specta]
pub(crate) fn nav_fly_to(app: AppHandle, target: Option<Target>) {
    let none = target.is_none();
    with(|nav| nav.tracker.fly_to(target));
    if none {
        crate::overlay_nav::stop(&app);
    }
}

/// The player says where the ship is, m from the body's middle.
#[tauri::command]
#[specta::specta]
pub(crate) async fn nav_here(
    app: AppHandle,
    channel: String,
    body: String,
    at: [f64; 3],
) -> Result<(), AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    let radius = (cooked.star_map().map.systems.iter())
        .flat_map(|s| &s.bodies)
        .find(|b| b.id == body)
        .map(|b| b.radius * 1000.0)
        .ok_or_else(|| AppError::Config("this body is not on the map".into()))?;
    with(|nav| nav.tracker.here(&Ground { id: body, radius }, at));
    Ok(())
}

/// A place or a body one was at, by its star map entry.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct StayView {
    pub place: String,
    /// Unix milliseconds.
    #[specta(type = f64)]
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct TrailView {
    /// Where one was, in order, for each session.
    pub sessions: Vec<Vec<StayView>>,
    pub flown: Vec<FlownView>,
}

/// Where the player has been in the last `days`; `0`: in the session being
/// played, or the last one.
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_trail(
    app: AppHandle,
    channel: String,
    days: u32,
) -> Result<TrailView, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    // The feed keeps the session on a queue: what is on it goes first.
    let _ = crate::session::session_state(app.clone()).await;
    tauri::async_runtime::spawn_blocking(move || {
        let day = 24 * 60 * 60 * 1000;
        let since =
            (days > 0).then(|| chrono::Utc::now().timestamp_millis() - i64::from(days) * day);
        let areas = crate::session::areas(&app, &channel, since);
        let places = cooked.star_areas(&cooked.star_map());
        let sessions: Vec<Vec<StayView>> = (areas.iter())
            .map(|visits| {
                let mut stays: Vec<StayView> = Vec::new();
                for v in visits {
                    let Some(place) = places.get(&v.area) else {
                        continue;
                    };
                    if stays.last().is_none_or(|s| s.place != *place) {
                        stays.push(StayView {
                            place: place.clone(),
                            at: v.at,
                        });
                    }
                }
                stays
            })
            .filter(|stays| !stays.is_empty())
            .collect();
        let first = since.or_else(|| Some(sessions.first()?.first()?.at));
        let _one = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut flown: Vec<FlownView> = app_kit::load_json(&flown_path());
        flown.retain(|f| first.is_some_and(|first| f.until >= first));
        TrailView { sessions, flown }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// Plays a recorded session's telemetry (`STARLUME_NAV_REPLAY`, a capture's
/// `telemetry.jsonl.gz`) into the tracker, from `STARLUME_NAV_SKIP` seconds
/// on, `STARLUME_NAV_SPEED` times as fast: the map in flight without the
/// game. Dev builds only.
#[cfg(debug_assertions)]
pub(crate) fn replay(app: &AppHandle) {
    let Some(file) = std::env::var_os("STARLUME_NAV_REPLAY").map(PathBuf::from) else {
        return;
    };
    let number = |name: &str| std::env::var(name).ok()?.parse::<f64>().ok();
    let speed = number("STARLUME_NAV_SPEED").unwrap_or(1.0);
    let skip = number("STARLUME_NAV_SKIP").unwrap_or(0.0) as i64 * 1000;
    let app = app.clone();
    std::thread::spawn(move || {
        let frames = svc_telemetry::capture::read(&file).unwrap_or_default();
        let Some(first) = frames.first().map(|f| f.0 + skip) else {
            tracing::warn!("nav: nothing to play in {}", file.display());
            return;
        };
        tracing::info!("nav: playing {} frames", frames.len());
        let start = std::time::Instant::now();
        for (ms, frame) in frames.iter().filter(|f| f.0 >= first) {
            let wait = (ms - first) as f64 / 1000.0 / speed - start.elapsed().as_secs_f64();
            if wait > 0.0 {
                std::thread::sleep(std::time::Duration::from_secs_f64(wait));
            }
            on_frame(&app, *ms, frame);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_way_is_kept_with_fewer_points() {
        let flown = Flown {
            body: "moon".into(),
            since: 1,
            until: 2,
            points: (0..1500).map(|n| [f64::from(n), 0.4, 0.0]).collect(),
        };
        let kept = FlownView::from(flown);
        assert!(kept.points.len() <= POINTS + 1 && kept.points.len() > POINTS / 2);
        assert_eq!(kept.points[0], [0, 0, 0]);
        assert_eq!(kept.points.last(), Some(&[1499, 0, 0]));
    }

    enum Came {
        Log(LogEvent),
        Frame(Box<svc_telemetry::Frame>),
    }

    fn env(name: &str) -> String {
        std::env::var(name).unwrap_or_else(|_| panic!("set {name}"))
    }

    fn game_data() -> Arc<CookedData> {
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: env("STARLUME_REAL_P4K").into(),
            build_id: "None".into(),
            version: env("STARLUME_REAL_VERSION"),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        service.load(&install, |_| {}).expect("read the game data")
    }

    /// Real logs and the captures of the same evenings, in the order it all
    /// came in. `STARLUME_LOGS` and `STARLUME_CAPTURES`, each `a;b`.
    fn sessions() -> Vec<(i64, Came)> {
        let mut all: Vec<(i64, Came)> = Vec::new();
        for log in env("STARLUME_LOGS").split(';') {
            for event in svc_log::read_log(std::path::Path::new(log)).unwrap() {
                let at = chrono::DateTime::parse_from_rfc3339(&event.ts).unwrap();
                all.push((at.timestamp_millis(), Came::Log(event)));
            }
        }
        for capture in env("STARLUME_CAPTURES").split(';') {
            let frames = svc_telemetry::capture::read(std::path::Path::new(capture)).unwrap();
            all.extend((frames.into_iter()).map(|(ms, f)| (ms, Came::Frame(Box::new(f)))));
        }
        all.sort_by_key(|(at, _)| *at);
        all
    }

    /// Which drives real flights tell, and how long each course was said to
    /// take against what the game said as the jump began.
    #[test]
    #[ignore = "needs the game data, real logs and captures"]
    fn flights_tell_the_drive_and_how_long_a_course_takes() {
        let cooked = game_data();
        let mut nav = Nav {
            names: Some(names_of(&cooked)),
            ..Nav::default()
        };
        let mut said: Option<CourseView> = None;
        let mut is: HashMap<String, String> = HashMap::new();
        let (mut right, mut wrong, mut jumps, mut way) = (0, 0, false, (0.0, 0.0));
        for (ms, came) in sessions() {
            let frame = match came {
                Came::Log(event) => {
                    nav.note(&event, false);
                    if let LogEventKind::QuantumFuelEstimated { .. } = event.event {
                        (said, way) = (nav.course(), (0.0, 0.0));
                        println!("{} {:?}", event.ts, said.as_ref().map(|c| (&c.to, c.trip)));
                    }
                    continue;
                }
                Came::Frame(frame) => frame,
            };
            nav.numbers.frame(ms, &frame);
            let names = nav.names.as_ref().unwrap();
            nav.space.frame(&names.places, &frame, None);
            if let Some(ship) = nav.space.asks().map(str::to_owned) {
                if let Some(burns) = mod_ships::quantum_burns(&cooked, &ship) {
                    nav.routes.stock(ship.clone(), burns);
                }
                let drives = drives_of(&cooked, &ship);
                println!("{ship}: {} drives fit", drives.len());
                nav.drives.fit(ship.clone(), drives);
                nav.space.stock(ship, None);
            }
            nav.drive(ms, &frame);
            let new = nav.drives.take_changed();
            let ship = nav.space.ship().to_owned();
            let now = nav.drives.drive(&ship).and_then(|d| d.name.clone());
            if now.as_ref() != is.get(&ship) {
                println!(
                    "  {ms} {ship} has {now:?}, {:?}",
                    new.map(|n| n[&ship].clone())
                );
                match now {
                    Some(now) => is.insert(ship, now),
                    None => is.remove(&ship),
                };
            }
            let jump = nav.space.state().jump;
            if let Some((jump, false)) = jump.as_ref().map(|j| (j, jumps)) {
                // A way can have several jumps.
                if let Some((trip, eta)) = (said.as_ref().and_then(|c| c.trip))
                    .zip(jump.arrival)
                    .filter(|_| jump.all > BROKEN_OFF)
                {
                    nav.course = None;
                    way = (way.0 + jump.all, way.1 + eta);
                    if trip.far.is_some_and(|far| (way.0 - far).abs() < 0.005) {
                        let fits = way.1 > trip.quickest - 0.5 && way.1 < trip.slowest + 0.5;
                        println!("  took {:.1} s, said {trip:.1?}: {fits}", way.1);
                        *(if fits { &mut right } else { &mut wrong }) += 1;
                        said = None;
                    }
                }
            }
            jumps = jump.is_some();
        }
        println!("{right} right, {wrong} wrong, {is:?}");
        assert!(right > 0 && wrong == 0);
    }

    /// What each course was taken for as it was set, and where it went.
    #[test]
    #[ignore = "needs the game data, real logs and captures"]
    fn courses_are_named_by_their_fuel() {
        let cooked = game_data();
        let map = cooked.star_map();
        let mut nav = Nav {
            names: Some(names_of(&cooked)),
            ..Nav::default()
        };
        let mut taken: HashMap<String, String> = HashMap::new();
        let (mut right, mut wrong) = (0, 0);
        for (ms, came) in sessions() {
            let event = match came {
                Came::Frame(frame) => {
                    nav.numbers.frame(ms, &frame);
                    let names = nav.names.as_ref().unwrap();
                    nav.space.frame(&names.places, &frame, None);
                    if let Some(ship) = nav.space.asks().map(str::to_owned) {
                        if let Some(burns) = mod_ships::quantum_burns(&cooked, &ship) {
                            println!("{ship} burns {burns}");
                            nav.routes.stock(ship.clone(), burns);
                        }
                        nav.space.stock(ship, None);
                    }
                    continue;
                }
                Came::Log(event) => event,
            };
            nav.note(&event, false);
            let names = nav.names.as_ref().unwrap();
            let entry = |to: &str| nav.numbers.get(to).and_then(|known| names.entry(known));
            match &event.event {
                LogEventKind::QuantumFuelEstimated {
                    vehicle_class,
                    destination,
                    fuel,
                } => {
                    let to = entry(destination).map(str::to_owned);
                    let name = to.as_deref().and_then(|to| map.name_of(to));
                    println!("{} {vehicle_class:?} {fuel} to {name:?}", event.ts);
                    if let Some(to) = to {
                        taken.insert(destination.clone(), to);
                    }
                }
                LogEventKind::QuantumArrived { .. } => {
                    for (number, to) in std::mem::take(&mut taken) {
                        let Some(known @ Known::Named(_)) = nav.numbers.get(&number) else {
                            taken.insert(number, to);
                            continue;
                        };
                        let is = names.entry(known);
                        *(if is == Some(&*to) {
                            &mut right
                        } else {
                            &mut wrong
                        }) += 1;
                        println!("  went to {:?}", is.and_then(|is| map.name_of(is)));
                    }
                }
                _ => {}
            }
        }
        println!("{right} right, {wrong} wrong");
        assert_eq!(wrong, 0);
    }

    /// Every jump of recorded sessions: where it went, by the telemetry and by
    /// its length alone, and the range after it.
    #[test]
    #[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE and STARLUME_CAPTURES"]
    fn recorded_jumps_go_where_they_are_long_enough_for() {
        let cooked = game_data();
        let index = cooked.star_map();
        let called: HashMap<&str, &str> = (index.map.systems.iter())
            .flat_map(|s| {
                let bodies = s.bodies.iter().map(|b| (b.id.as_str(), b.name.as_str()));
                bodies.chain(s.places.iter().map(|p| (p.id.as_str(), p.name.as_str())))
            })
            .collect();
        let name = |id: &Option<String>| id.as_deref().map_or("?", |id| called[id]).to_owned();
        let names = names_of(&cooked);
        let (mut named, mut right, mut wrong) = (0, 0, 0);
        for file in env("STARLUME_CAPTURES").split(';') {
            let frames = svc_telemetry::capture::read(std::path::Path::new(file)).unwrap();
            // One as it is, one that is told no destination.
            let (mut space, mut blind) = (Space::default(), Space::default());
            let mut was: Option<(svc_nav::Jump, Option<String>)> = None;
            for (_, frame) in frames {
                space.frame(&names.places, &frame, None);
                let mut without = frame;
                if let Some(q) = without.vehicle.as_mut().and_then(|v| v.quantum.as_mut()) {
                    q.destination = None;
                }
                blind.frame(&names.places, &without, None);
                if let Some(ship) = space.asks().map(str::to_owned) {
                    let range = mod_ships::quantum_range(&cooked, &ship);
                    println!("{ship}: {range:.0?} Gm as sold");
                    space.stock(ship, range.map(|gm| 1.0 / gm));
                }
                let now = space.state();
                match now.jump {
                    Some(jump) => {
                        let guess = blind.state().jump.and_then(|j| j.to);
                        was = Some((jump, guess));
                    }
                    None => {
                        let Some((jump, guess)) = was.take() else {
                            continue;
                        };
                        println!(
                            "{} to {}, by length {}: {:.3} Gm, {:.3} left, then at {}, range {:.0?}",
                            name(&jump.from),
                            name(&jump.to),
                            name(&guess),
                            jump.all,
                            jump.left,
                            name(&now.place),
                            now.range,
                        );
                        if let (Some(to), Some(guess)) = (&jump.to, &guess) {
                            named += 1;
                            right += usize::from(to == guess);
                            wrong += usize::from(to != guess);
                        }
                    }
                }
            }
        }
        println!("{named} by length: {right} right, {wrong} wrong");
    }
}
