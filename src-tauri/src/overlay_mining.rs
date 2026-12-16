//! The overlay's mining layer (decision 01a20c94, layer 1; the design is
//! decision 01a21715, board Overlay2Panels: two plates at fixed spots):
//! reads the game's mining HUD by itself and puts
//! how to crack the rock over the game.
//!
//! **What runs, and when.** A worker exists only while the overlay is on
//! with this layer, and does nothing while the overlay isn't over the game
//! (tabbed out, game closed). Over the game it ticks 8 times a second, and
//! looks at the screen only while there is something to read:
//! - with the telemetry stream read, only while you sit in a ship whose
//!   stock loadout carries a mining laser (`telemetry::seat`; a vehicle
//!   the data doesn't list isn't ruled out). The stream opted into but not
//!   served (the main menu, a loading screen) is nobody seated; with the
//!   opt-in off, always;
//! - once a second ([`SCAN_EVERY`]) the SCAN RESULTS panel: a panel found
//!   once is looked for again only around where it was
//!   (`mod_mining::Search::Near`, about 0.07 s); with none known, the whole
//!   frame is searched upright every [`ACQUIRE_EVERY`] seconds (about
//!   0.4 s), backing off to every [`ACQUIRE_MAX`] while none turns up;
//! - with the panel found, the CHARGE LEVEL arc beside it is traced once,
//!   and from then on every tick reads the charge and the laser throttle
//!   from a capture of only the arc's rectangle (`Arc::bounds`, a few
//!   hundred px a side; under 5 ms a tick).
//!
//! The capture is a `svc_capture::Session` kept open while the layer reads,
//! dropped as soon as it doesn't (gated, tabbed out).
//!
//! **What the page gets.** A reading every check confirmed (its fields
//! changed since the card) is taken at once when the model check placed it
//! ([`ScanReading::basis`]), else once a second frame read it the same; it
//! is solved against the calculator's loadout, as the Calculator does, and
//! pushed ([`OVERLAY_MINING_EVENT`]); what the layer waits for
//! ([`OVERLAY_PHASE_EVENT`]); the arc's shape when it is traced or lost
//! ([`OVERLAY_ARC_EVENT`]), and each tick's charge and throttle
//! ([`OVERLAY_LIVE_EVENT`]). [`overlay_mining_state`] and
//! [`overlay_mining_hud`] are the catch-up for a page that mounts later.
//! The panel gone for [`CLEAR_AFTER`] seconds clears it all, and so does
//! the panel showing another rock, or none, for [`OTHER_AFTER`] reads that
//! weren't taken: a card never stays beside a rock it isn't of.
//!
//! **Memory.** The worker keeps the mining catalog, the HUD names and the
//! throttle's rendered digits (a few MB), not the cooked game data: that
//! is evicted again after the catalog is built while the main window is
//! hidden ("cooked data is evictable", CLAUDE.md). With sc-screenscan
//! reading the scan panel (`overlay_screen`), also the HUD layout, the
//! game's HUD fonts and the session's rendered templates, on the session's
//! thread; they go with the worker.
//!
//! **Which reader.** The scan panel is read by the old reader
//! (`mod_mining::read_scan_in`) or by sc-screenscan's session, which votes
//! every value over the frames and takes it once settled
//! (`STARLUME_SCAN_READER`, [`overlay_screen::wanted`]). The session reads
//! with the HUD layout of the ship you sit in ([`Ships::hud_ship`]: the
//! telemetry stream's seat, else the Golem's), rebuilt when that changes.
//! The charge arc and the throttle are read by Starlume's own readers
//! either way, traced from the panel spot the reading gives, where the
//! spot's calibration holds ([`arc_wanted`]).
//!
//! **Debug.** Over a dev build's stand-in (`overlay_debug`), frames come
//! from `STARLUME_OVERLAY_FRAMES`: a recording (played at 8 frames a
//! second, round and round, scaled to 2560x1440; needs ffmpeg on PATH) or a
//! folder of screenshots (each held [`DEBUG_HOLD`] ticks); the telemetry
//! gate is skipped.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mod_mining::hud::screen::SHIP;
use mod_mining::{
    Arc as ChargeArc, Catalog, HudMode, NameSet, PanelSpot, ScanReading, Search, ThrottleReader,
};
use svc_capture::gfxfont::Font;
use svc_capture::{Frame, Rect};
use svc_data::hud::MINING_HUD_SHIPS;
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::mining::MiningReportView;
use crate::mining_capture::ScanReadingView;
use crate::overlay::Showing;
use crate::overlay_screen::{self, ScreenReader};

pub(crate) const LAYER: &str = "mining";
pub(crate) const OVERLAY_MINING_EVENT: &str = "overlay:mining";
pub(crate) const OVERLAY_ARC_EVENT: &str = "overlay:mining-arc";
pub(crate) const OVERLAY_LIVE_EVENT: &str = "overlay:mining-live";
pub(crate) const OVERLAY_PHASE_EVENT: &str = "overlay:mining-phase";

const TICK: Duration = Duration::from_millis(125);
/// Ticks between reads of the scan panel (once a second).
const SCAN_EVERY: u32 = 8;
/// Scan reads between whole-frame searches while no panel is known: from
/// this, doubled after each search that finds none, up to [`ACQUIRE_MAX`]
/// (flying about without scanning costs the game little).
const ACQUIRE_EVERY: u32 = 5;
const ACQUIRE_MAX: u32 = 60;
/// Scan reads without the panel before it is searched for anew.
const LOSE_AFTER: u32 = 3;
/// Scan reads without the panel before the card and the arc go (6 kept the
/// last rock's card beside the next rock's scan, playtest 2026-12-09).
const CLEAR_AFTER: u32 = 3;
/// Scan reads in a row, none of them taken, that show another rock than the
/// card's (or an empty panel) before the card goes. One frame can misread a
/// row; three in a row don't.
const OTHER_AFTER: u32 = 3;
/// Scan reads in a row that found the panel but no reading to take before
/// the layer says it can't read the scan (glare on the panel).
const UNREADABLE_AFTER: u32 = 5;
/// Ticks each recorded screenshot is shown in debug mode (4 s).
const DEBUG_HOLD: u32 = 32;
/// A recording's frames, as the debug stand-in plays them.
const VIDEO_SIZE: (u32, u32) = (2560, 1440);
/// The panel this far from where the arc was traced (reference px): the
/// HUD moved, trace it anew. Well past the sway the shift follows (the
/// panel's spot moves 10 to 15 px while the laser shakes the HUD).
const RETRACE_PX: f32 = 40.0;
/// How far the traced arc's size may differ from the panel's (both are the
/// same HUD, scaled alike).
const ARC_SIZE_SLACK: f32 = 0.15;
/// Throttle readings the shown value is the median of, and how many of
/// them must have read.
const THROTTLE_RUN: usize = 5;
const THROTTLE_QUORUM: usize = 3;
/// A charge read as nothing right after one of at least [`CHARGE_HELD_FROM`]
/// is glare on the arc (the laser's flare, a bright rock behind it), not
/// the charge: a real one drains, it doesn't vanish between two reads. The
/// last charge stands for this long; a crack or the beam cut shows that
/// much late. On a 1,831 t rock 3 of 4 reads were such zeros, 24 flips in
/// 42 s, each putting the plan's first step on the plate (playtest
/// 2026-12-09).
const CHARGE_HOLD: Duration = Duration::from_secs(2);
const CHARGE_HELD_FROM: f32 = 0.10;
const CHARGE_GONE: f32 = 0.01;
/// The share of the traced curve's top part that must lie on the arc's
/// line for its charge to count (`mod_mining::Charge::fit`).
const ARC_FIT: f32 = 0.5;
/// A throttle reading matching the rendered value this well is taken
/// (the recordings read 0.84 on average).
const THROTTLE_SCORE: f32 = 0.6;

/// The mining layer's plates and what they show ([`AppSettings::overlay_mining`]).
/// Facts are ids the overlay page lists; one it doesn't know is ignored.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(default)]
pub struct OverlayMiningSettings {
    /// The rock plate, right of SCAN RESULTS. Default ON.
    pub rock: bool,
    /// What the rock plate shows besides its status line: `verdict`,
    /// `mass`, `time`, `tries`, `scu`, `composition`, `heaviest`, `steps`.
    pub rock_facts: Vec<String>,
    /// The live plate, under the LASER readout. Default ON.
    pub live: bool,
    /// What the live plate shows besides the instruction: `charge`, `bar`,
    /// `next`.
    pub live_facts: Vec<String>,
    /// Read only while seated in a ship that carries a mining laser (needs
    /// the telemetry stream; without it every vehicle reads). Default ON.
    pub ships_only: bool,
}

impl Default for OverlayMiningSettings {
    fn default() -> Self {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Self {
            rock: true,
            rock_facts: ids(&["verdict", "mass", "time", "scu", "heaviest", "steps"]),
            live: true,
            live_facts: ids(&["charge", "bar", "next"]),
            ships_only: true,
        }
    }
}

/// What the mining layer shows: the panel as read and how to crack it.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMiningView {
    pub reading: ScanReadingView,
    /// `None` while the reading lacks something the solve needs.
    pub report: Option<MiningReportView>,
    /// Why there is no report.
    pub error: Option<String>,
}

/// The game's CHARGE LEVEL arc, as traced: where the marks and the
/// instruction go. In the overlay window's physical px.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMiningArc {
    /// The arc's point at each whole percent of charge (index 0..=100),
    /// before a frame's sway.
    pub points: Vec<[f32; 2]>,
    /// The laser throttle readout's box: left, top, right, bottom.
    pub readout: [f32; 4],
    /// The HUD's size against the reference (arc 557 px tall at
    /// 2560x1440).
    pub scale: f32,
}

/// One tick's reading of the arc and the throttle.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMiningLive {
    /// The charge, as a share of the arc (0..1).
    pub charge: f32,
    /// The laser throttle in percent; `None` while it doesn't read.
    pub throttle: Option<u8>,
    /// The HUD's sway against the traced arc, px.
    pub shift: [i32; 2],
    /// The HUD is in extraction mode: the arc is the cargo gauge and the
    /// readout a rate, so there is no charge and nothing to set.
    pub extraction: bool,
}

/// What the layer is waiting for, said on its rock plate; `None` (no
/// plate) while it is gated (not a mining ship, not over the game).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OverlayMiningPhase {
    /// No scan panel seen: scan the rock.
    Look,
    /// The panel is read, nothing to take yet; `agreed` reads of the same
    /// reading so far (an unplaced reading needs two).
    Reading { agreed: u8 },
    /// The panel is seen, but [`UNREADABLE_AFTER`] reads in a row gave
    /// nothing to take.
    Unreadable,
    /// The game's own scan is incomplete (all inert, under server lag):
    /// scan the rock again.
    Incomplete,
    /// The rock is shown; `at` when it was read, ms since the epoch.
    Shown { at: f64 },
}

/// The arc, its live reading and the phase now (catch-up for the overlay
/// page).
#[derive(Debug, Clone, Default, serde::Serialize, specta::Type)]
pub struct OverlayMiningHud {
    pub arc: Option<OverlayMiningArc>,
    pub live: Option<OverlayMiningLive>,
    pub phase: Option<OverlayMiningPhase>,
}

/// A rock the layer read and solved, for the Mining page's Overlay tab.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayRockView {
    /// When it was first read, ms since the epoch.
    pub at: f64,
    pub view: OverlayMiningView,
}

/// How the layer's reading goes (pushed on every scan read that found the
/// panel: once a second while mining).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMiningReads {
    /// Scan reads that found the panel, and those whose every value
    /// checked out.
    pub panels: u32,
    pub confirmed: u32,
    /// The median scan read lately, ms.
    pub read_ms: Option<f32>,
    /// Counts up whenever the rock list changes (refetch it then).
    pub rocks: u32,
    /// Scans that didn't confirm, kept to label (this run).
    pub kept: u32,
}

/// The layer's state for the Overlay tab.
#[derive(Debug, Clone, Default, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMiningStatus {
    /// Why scans can't be read (the reader's data or the install missing).
    pub problem: Option<String>,
    /// The folder the reads are recorded to (STARLUME_OVERLAY_RECORD).
    pub recording: Option<String>,
    /// The rocks read since Starlume started, newest first.
    pub rocks: Vec<OverlayRockView>,
    pub reads: OverlayMiningReads,
}

pub(crate) const OVERLAY_READS_EVENT: &str = "overlay:mining-reads";
/// Rocks kept for the tab (a long session's worth; each is a few kB).
const ROCKS_KEPT: usize = 40;
/// Scan read times the median is taken over.
const READ_TIMES: usize = 20;

static STATUS: Mutex<OverlayMiningStatus> = Mutex::new(OverlayMiningStatus {
    problem: None,
    recording: None,
    rocks: Vec::new(),
    reads: OverlayMiningReads {
        panels: 0,
        confirmed: 0,
        read_ms: None,
        rocks: 0,
        kept: 0,
    },
});
static READ_MS: Mutex<VecDeque<f32>> = Mutex::new(VecDeque::new());

/// The layer's state now (the Overlay tab's load).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_mining_status() -> OverlayMiningStatus {
    STATUS.lock().unwrap().clone()
}

/// Open the folder the unconfirmed scans are kept in.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_captures_reveal(app: AppHandle) -> Result<(), crate::error::AppError> {
    use tauri_plugin_opener::OpenerExt;
    let dir = crate::mining_capture::overlay_captures_dir();
    std::fs::create_dir_all(&dir).map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| crate::error::AppError::Internal(e.to_string()))
}

fn push_reads(app: &AppHandle) {
    let reads = STATUS.lock().unwrap().reads.clone();
    let _ = app.emit(OVERLAY_READS_EVENT, reads);
}

/// A scan read that found the panel: count it, and its time.
fn note_read(app: &AppHandle, confirmed: bool, ms: Option<f32>) {
    let median = ms.map(|ms| {
        let mut times = READ_MS.lock().unwrap();
        if times.len() == READ_TIMES {
            times.pop_front();
        }
        times.push_back(ms);
        let mut v: Vec<f32> = times.iter().copied().collect();
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    });
    {
        let mut s = STATUS.lock().unwrap();
        s.reads.panels += 1;
        s.reads.confirmed += u32::from(confirmed);
        if median.is_some() {
            s.reads.read_ms = median;
        }
    }
    push_reads(app);
}

fn set_problem(app: &AppHandle, problem: Option<String>) {
    let mut s = STATUS.lock().unwrap();
    if s.problem == problem {
        return;
    }
    s.problem = problem;
    s.reads.rocks += 1;
    drop(s);
    push_reads(app);
}

/// The same rock: its name and mass (the panel's other values move with
/// the beam).
fn same_rock(a: &ScanReadingView, b: &ScanReadingView) -> bool {
    a.rock_name == b.rock_name
        && match (a.mass, b.mass) {
            (Some(x), Some(y)) => (x - y).abs() <= 0.5,
            _ => false,
        }
}

/// A solved rock joins the tab's list (one read again updates its entry).
fn note_rock(app: &AppHandle, view: &OverlayMiningView) {
    if view.report.is_none() {
        return;
    }
    let at = now_ms();
    {
        let mut s = STATUS.lock().unwrap();
        match s
            .rocks
            .iter_mut()
            .find(|r| same_rock(&r.view.reading, &view.reading))
        {
            Some(r) => r.view = view.clone(),
            None => {
                s.rocks.insert(
                    0,
                    OverlayRockView {
                        at,
                        view: view.clone(),
                    },
                );
                s.rocks.truncate(ROCKS_KEPT);
            }
        }
        s.reads.rocks += 1;
    }
    push_reads(app);
}

struct Worker {
    task: tauri::async_runtime::JoinHandle<()>,
}

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
/// The card shown now, for a page that mounts after it was pushed.
static SHOWN: Mutex<Option<OverlayMiningView>> = Mutex::new(None);
/// The arc and its reading shown now, likewise.
static HUD: Mutex<OverlayMiningHud> = Mutex::new(OverlayMiningHud {
    arc: None,
    live: None,
    phase: None,
});

/// Start or stop the worker with the overlay's switch and this layer's.
pub(crate) fn sync(app: &AppHandle) {
    let wanted = {
        let s = app.state::<AppState>().settings.lock().unwrap().clone();
        s.overlay_enabled && s.overlay_layers.iter().any(|l| l == LAYER)
    };
    let mut worker = WORKER.lock().unwrap();
    match (wanted, worker.is_some()) {
        (true, false) => {
            let task = tauri::async_runtime::spawn(run(app.clone()));
            *worker = Some(Worker { task });
        }
        (false, true) => {
            if let Some(w) = worker.take() {
                w.task.abort();
            }
            drop(worker);
            show(app, None);
            show_arc(app, None);
            show_phase(app, None);
        }
        _ => {}
    }
}

/// The card shown now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_mining_state() -> Option<OverlayMiningView> {
    SHOWN.lock().unwrap().clone()
}

/// The arc and its live reading now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_mining_hud() -> OverlayMiningHud {
    HUD.lock().unwrap().clone()
}

fn show(app: &AppHandle, view: Option<OverlayMiningView>) {
    match &view {
        Some(v) => tracing::debug!(
            rock = ?v.reading.rock_name,
            mass = ?v.reading.mass,
            solved = v.report.is_some(),
            error = ?v.error,
            "overlay mining: card"
        ),
        None => tracing::debug!("overlay mining: no card"),
    }
    if let Some(v) = &view {
        note_rock(app, v);
    }
    *SHOWN.lock().unwrap() = view.clone();
    let _ = app.emit(OVERLAY_MINING_EVENT, view);
}

/// A new arc (or none): its live reading goes with it.
fn show_arc(app: &AppHandle, arc: Option<OverlayMiningArc>) {
    let mut hud = HUD.lock().unwrap();
    if hud.arc == arc {
        return;
    }
    tracing::debug!(
        traced = arc.is_some(),
        bottom = ?arc.as_ref().map(|a| a.points[0]),
        middle = ?arc.as_ref().map(|a| a.points[50]),
        top = ?arc.as_ref().map(|a| a.points[100]),
        readout = ?arc.as_ref().map(|a| a.readout),
        scale = ?arc.as_ref().map(|a| a.scale),
        "overlay mining: arc"
    );
    hud.arc = arc.clone();
    hud.live = None;
    drop(hud);
    let _ = app.emit(OVERLAY_ARC_EVENT, arc);
    let _ = app.emit(OVERLAY_LIVE_EVENT, None::<OverlayMiningLive>);
}

fn show_phase(app: &AppHandle, phase: Option<OverlayMiningPhase>) {
    let mut hud = HUD.lock().unwrap();
    if hud.phase == phase {
        return;
    }
    tracing::debug!(?phase, "overlay mining: phase");
    hud.phase = phase;
    drop(hud);
    let _ = app.emit(OVERLAY_PHASE_EVENT, phase);
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

fn show_live(app: &AppHandle, live: OverlayMiningLive) {
    let mut hud = HUD.lock().unwrap();
    if hud.live.as_ref() == Some(&live) {
        return;
    }
    hud.live = Some(live.clone());
    drop(hud);
    let _ = app.emit(OVERLAY_LIVE_EVENT, Some(live));
}

/// What a reading is read with, built once per worker.
struct Reader {
    catalog: Arc<Catalog>,
    names: Arc<NameSet>,
    /// The throttle readout's face; `None` when the game's fonts didn't
    /// give it (the charge still reads).
    font: Option<Arc<Font>>,
    ships: Ships,
    /// The last vehicle the telemetry stream seated you in, by class: it
    /// stands while the seat is unknown (a loading screen, the stream
    /// gone), so the session isn't rebuilt for nothing.
    seat: Option<String>,
    /// The ship whose HUD layout the session reads ([`Ships::hud_ship`]).
    ship: String,
    /// sc-screenscan's session, when it reads the scan panel
    /// ([`overlay_screen::wanted`]) and the ship's HUD layout is there.
    screen: Option<Arc<ScreenReader>>,
    /// What a session is built for once its layout lands.
    install: svc_data::InstallRef,
    index: PathBuf,
}

/// The cooked HUD layout `record` (a mining ship) reads with: its own, else
/// that of the one cooked ship whose hull (geometry, maker) is its own. Two
/// cooked ships on one hull leave it unsaid.
fn hud_of<H: PartialEq>(
    record: &str,
    hull: Option<&H>,
    cooked: &[(&'static str, H)],
) -> Option<&'static str> {
    if let Some(own) = MINING_HUD_SHIPS
        .iter()
        .find(|s| s.eq_ignore_ascii_case(record))
    {
        return Some(own);
    }
    let hull = hull?;
    let mut same = cooked.iter().filter(|(_, h)| h == hull).map(|(s, _)| *s);
    match (same.next(), same.next()) {
        (Some(s), None) => Some(s),
        _ => None,
    }
}

/// The player vehicles by class name (lower case), those whose stock
/// loadout carries a mining laser, and the HUD layout each mining ship
/// reads with.
#[derive(Default)]
struct Ships {
    listed: HashSet<String>,
    mining: HashSet<String>,
    /// A mining ship (lower case) → the record name of the ship whose HUD
    /// layout it reads with: its own when one is cooked for it, else that
    /// of the one cooked ship with the same hull and maker (an edition of
    /// it: the HUD's cards are placed from the hull, styled by the maker).
    huds: HashMap<String, String>,
}

impl Ships {
    fn of(cooked: &svc_data::CookedData, catalog: &Catalog) -> Self {
        let lasers: HashSet<&str> = catalog.lasers.iter().map(|l| l.id.as_str()).collect();
        fn carries(mounted: &[svc_data::ships::Mounted], lasers: &HashSet<&str>) -> bool {
            mounted.iter().any(|m| {
                m.item
                    .is_some_and(|g| lasers.contains(g.to_string().as_str()))
                    || carries(&m.children, lasers)
            })
        }
        let mut ships = Ships::default();
        // the cooked ships' hulls and makers
        let cooked_hulls: Vec<(&str, _)> = MINING_HUD_SHIPS
            .iter()
            .filter_map(|&s| {
                let (_, v) = cooked.ships.by_record_name(s)?;
                Some((s, (v.geometry.clone()?, v.manufacturer)))
            })
            .collect();
        for e in &cooked.ships.listed {
            let name = e.record_name.to_ascii_lowercase();
            if let Some((_, v)) = cooked.ships.by_record_name(&e.record_name)
                && carries(&v.stock, &lasers)
            {
                ships.mining.insert(name.clone());
                let hull = v.geometry.clone().map(|g| (g, v.manufacturer));
                if let Some(hud) = hud_of(&e.record_name, hull.as_ref(), &cooked_hulls) {
                    ships.huds.insert(name.clone(), hud.to_string());
                }
            }
            ships.listed.insert(name);
        }
        ships
    }

    /// Whether sitting in `class` rules mining out: a listed vehicle
    /// without a mining laser does; one the data doesn't list doesn't.
    fn rules_out(&self, class: &str) -> bool {
        let c = class.to_ascii_lowercase();
        self.listed.contains(&c) && !self.mining.contains(&c)
    }

    /// The ship whose HUD layout reads the scan panel when `seat` (a class,
    /// as the telemetry stream names it) is the vehicle you sit in: a
    /// mining ship's own (or its edition's base's), the mining ship itself
    /// when it has none (it then reads with the old reader); anything else,
    /// or no seat known, the Golem's. The calculator's loadout names no
    /// ship (lasers and a gadget), so it can't say.
    fn hud_ship(&self, seat: Option<&str>) -> String {
        let Some(class) = seat else {
            return SHIP.to_string();
        };
        let c = class.to_ascii_lowercase();
        match self.huds.get(&c) {
            Some(hud) => hud.clone(),
            None if self.mining.contains(&c) => class.to_string(),
            None => SHIP.to_string(),
        }
    }
}

async fn reader(app: &AppHandle) -> Result<Reader, String> {
    // The reader's learned data: shipped, or a retrained one in app data.
    if let Err(e) = mod_mining::load_scan_data(&crate::mining_capture::scan_data_path()) {
        return Err(format!("the HUD reader's data couldn't be read: {e}"));
    }
    let installs = crate::data::refresh_installs(app)
        .await
        .map_err(|e| e.to_string())?;
    let install = crate::data::default_install(&installs)
        .cloned()
        .ok_or("no Star Citizen install found")?;
    let catalog = crate::mining::catalog_for(app, &install.channel_key)
        .await
        .map_err(|e| e.to_string())?;
    let ships = match crate::data::cooked_for(app, &install.channel_key).await {
        Ok(cooked) => Ships::of(&cooked, &catalog),
        Err(e) => {
            tracing::warn!("overlay mining: no ship list, so no mining-ship check: {e}");
            Ships::default()
        }
    };
    tracing::debug!(
        mining = ships.mining.len(),
        listed = ships.listed.len(),
        "overlay mining: ships"
    );
    let index = app.state::<AppState>().data.asset_index_file(&install);
    let seat = crate::telemetry::seat().flatten();
    let ship = ships.hud_ship(seat.as_deref());
    let catalog = Arc::new(catalog);
    let for_names = catalog.clone();
    let (for_install, for_index, for_app, for_ship) =
        (install.clone(), index.clone(), app.clone(), ship.clone());
    let (names, font, screen) = tauri::async_runtime::spawn_blocking(move || {
        let (install, index) = (for_install, for_index);
        let names = crate::mining_capture::name_set(&install, &index, &for_names)?;
        let font = svc_data::read_p4k_file(&install.p4k_path, Some(&index), svc_data::HUD_FONTS)
            .ok()
            .and_then(|movie| mod_mining::readout_font(&movie));
        let screen = overlay_screen::wanted()
            .then(|| overlay_screen::reader_for(&for_app, &install, &index, for_names, &for_ship))
            .flatten();
        Ok::<_, crate::error::AppError>((names, font, screen))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    if font.is_none() {
        tracing::warn!("overlay mining: no throttle font in the game's HUD fonts");
    }
    // The catalog is all the layer keeps: with the main window hidden, the
    // cooked data goes again.
    let hidden = app
        .get_webview_window(crate::window::MAIN)
        .is_none_or(|w| !w.is_visible().unwrap_or(false));
    if hidden {
        app.state::<AppState>().data.evict();
    }
    Ok(Reader {
        catalog,
        names,
        font: font.map(Arc::new),
        ships,
        seat,
        ship,
        screen: screen.map(Arc::new),
        install,
        index,
    })
}

/// The session for the ship you sit in: rebuilt when the seat names a ship
/// with another HUD, or once its layout has cooked (the worker started
/// before it had). The old session is dropped before the next is built:
/// never two at once. Returns whether the ship changed: the panel and the
/// arc found for the last one are of another HUD.
async fn screen_for_seat(app: &AppHandle, r: &mut Reader) -> bool {
    if let Some(Some(class)) = crate::telemetry::seat() {
        r.seat = Some(class);
    }
    let want = r.ships.hud_ship(r.seat.as_deref());
    let switched = want != r.ship;
    if !overlay_screen::wanted() {
        // the old reader reads every ship; the ship still says where the
        // arc is traced
        r.ship = want;
        return switched;
    }
    let cooked = overlay_screen::cooked();
    if !switched && !(cooked && r.screen.is_none()) {
        return false;
    }
    if switched {
        tracing::info!(from = %r.ship, to = %want, "overlay mining: another ship's HUD");
    }
    r.screen = None;
    r.ship = want.clone();
    let (app, install, index, catalog) = (
        app.clone(),
        r.install.clone(),
        r.index.clone(),
        r.catalog.clone(),
    );
    r.screen = tauri::async_runtime::spawn_blocking(move || {
        overlay_screen::reader_for(&app, &install, &index, catalog, &want)
    })
    .await
    .ok()
    .flatten()
    .map(Arc::new);
    switched
}

/// Whether the charge arc is traced: from the session's panel spot where
/// its layout allows it ([`ScreenReader::arc`]); with the old reader on
/// the Golem only, the HUD that reader and the tracer are measured on (a
/// seat in another ship leaves nothing to check the arc's place against).
fn arc_wanted(r: &Reader) -> bool {
    match &r.screen {
        Some(s) => s.arc(),
        None => r.ship == SHIP,
    }
}

/// Debug frames: a folder of screenshots or a recording.
enum Recorded {
    /// Screenshots in name order, each held [`DEBUG_HOLD`] ticks, round
    /// and round.
    Shots {
        files: Vec<PathBuf>,
        next: usize,
        held: u32,
        frame: Option<Frame>,
    },
    /// A recording, one frame a tick, from the start again at its end.
    Video {
        path: PathBuf,
        ffmpeg: Option<(Child, ChildStdout)>,
        frame: Option<Frame>,
    },
}

impl Recorded {
    fn from_env() -> Option<Self> {
        if !cfg!(debug_assertions) {
            return None;
        }
        let path = PathBuf::from(std::env::var_os("STARLUME_OVERLAY_FRAMES")?);
        if path.is_file() {
            return Some(Self::Video {
                path,
                ffmpeg: None,
                frame: None,
            });
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(&path)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
            .collect();
        files.sort();
        (!files.is_empty()).then_some(Self::Shots {
            files,
            next: 0,
            held: 0,
            frame: None,
        })
    }

    /// This tick's frame.
    fn frame(&mut self) -> Option<&Frame> {
        match self {
            Self::Shots {
                files,
                next,
                held,
                frame,
            } => {
                if frame.is_none() || *held >= DEBUG_HOLD {
                    let path = &files[*next % files.len()];
                    *next += 1;
                    *held = 0;
                    *frame = Frame::open(path).ok();
                    tracing::debug!(file = %path.display(), "overlay mining: recorded frame");
                }
                *held += 1;
                frame.as_ref()
            }
            Self::Video {
                path,
                ffmpeg,
                frame,
            } => {
                let (w, h) = VIDEO_SIZE;
                // The last frame's buffer, refilled.
                let mut buf = frame
                    .take()
                    .map_or_else(|| vec![0u8; (w * h * 4) as usize], |f| f.0.into_raw());
                for _ in 0..2 {
                    if ffmpeg.is_none() {
                        *ffmpeg = spawn_ffmpeg(path);
                    }
                    let (_, out) = ffmpeg.as_mut()?;
                    if out.read_exact(&mut buf).is_ok() {
                        *frame = Frame::from_rgba(w, h, buf);
                        return frame.as_ref();
                    }
                    if let Some((mut child, _)) = ffmpeg.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
                None
            }
        }
    }
}

impl Drop for Recorded {
    fn drop(&mut self) {
        if let Self::Video {
            ffmpeg: Some((child, _)),
            ..
        } = self
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_ffmpeg(path: &std::path::Path) -> Option<(Child, ChildStdout)> {
    let (w, h) = VIDEO_SIZE;
    let mut child = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-vf",
            &format!("fps=8,scale={w}:{h}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| tracing::warn!("overlay mining: can't play the recording: {e}"))
        .ok()?;
    let out = child.stdout.take()?;
    tracing::debug!(file = %path.display(), "overlay mining: playing the recording");
    Some((child, out))
}

/// Where this tick's pictures come from.
enum Source {
    /// The game window; the capture is opened on first use.
    Game(Option<svc_capture::Session>),
    Recorded(Recorded),
}

/// This tick's pictures: the whole frame (scan reads and tracing), and the
/// arc's rectangle (live reads) with where it sits.
#[derive(Default)]
struct Grab {
    whole: Option<Frame>,
    part: Option<(Rect, Frame)>,
}

impl Source {
    fn grab(&mut self, whole: bool, region: Option<Rect>) -> Grab {
        match self {
            Self::Recorded(rec) => {
                let Some(f) = rec.frame() else {
                    return Grab::default();
                };
                Grab {
                    whole: whole.then(|| f.clone()),
                    part: region.map(|r| (r, f.crop(r))),
                }
            }
            Self::Game(session) => {
                if session.is_none() {
                    *session = svc_capture::Session::open()
                        .map_err(|e| tracing::debug!("overlay mining: no capture: {e}"))
                        .ok();
                }
                let Some(s) = session.as_mut() else {
                    return Grab::default();
                };
                let mut out = Grab::default();
                let ok = if whole {
                    s.frame().map(|f| {
                        out.part = region.map(|r| (r, f.crop(r)));
                        out.whole = Some(f);
                    })
                } else if let Some(r) = region {
                    s.region(r).map(|p| out.part = Some(p))
                } else {
                    Ok(())
                };
                if let Err(e) = ok {
                    // A window gone or minimised: open anew next time.
                    tracing::debug!("overlay mining: capture lost: {e}");
                    *session = None;
                }
                out
            }
        }
    }
}

/// The arc being read, with what it is read with.
struct Live {
    /// Where the panel was when the arc was traced.
    spot: PanelSpot,
    arc: ChargeArc,
    /// The arc's rectangle, and the arc moved into it.
    region: Rect,
    local: ChargeArc,
    throttle: Option<Arc<ThrottleReader>>,
    /// The last tick's throttle reading as read (recordings).
    last_throttle: Option<mod_mining::Throttle>,
    /// The last throttle readings, newest last.
    recent: VecDeque<Option<u8>>,
    charge: SteadyCharge,
    /// The mode the readout's label named last (glare hides the label for
    /// a few reads; the mode doesn't change then).
    mode: HudMode,
}

/// The charge as shown: the read one, but for a fall to nothing no charge
/// makes ([`CHARGE_HOLD`]).
#[derive(Default)]
struct SteadyCharge {
    last: f32,
    /// Since when a vanished charge is held.
    held: Option<std::time::Instant>,
}

impl SteadyCharge {
    fn take(&mut self, read: f32, now: std::time::Instant) -> f32 {
        if read >= CHARGE_GONE {
            self.held = None;
        } else if self.last >= CHARGE_HELD_FROM {
            let since = *self.held.get_or_insert(now);
            if now.duration_since(since) < CHARGE_HOLD {
                return self.last;
            }
        }
        self.last = read;
        read
    }
}

impl Live {
    fn traced(arc: ChargeArc, spot: PanelSpot, throttle: Option<Arc<ThrottleReader>>) -> Self {
        let region = arc.bounds();
        let local = arc.translated(-(region.x as i32), -(region.y as i32));
        Self {
            spot,
            arc,
            region,
            local,
            throttle,
            last_throttle: None,
            recent: VecDeque::new(),
            charge: SteadyCharge::default(),
            mode: HudMode::Fracture,
        }
    }

    /// Whether the panel at `spot` says the HUD moved off the traced arc.
    fn moved(&self, spot: &PanelSpot) -> bool {
        (spot.x - self.spot.x).hypot(spot.y - self.spot.y) > RETRACE_PX * spot.scale
    }

    /// The arc as the page draws it, in frame px.
    fn view(&self) -> OverlayMiningArc {
        let (l, t, r, b) = self.arc.readout((0, 0));
        OverlayMiningArc {
            points: (0..=100)
                .map(|p| {
                    let (x, y) = self.arc.point(p as f32 / 100.0, (0, 0));
                    [x, y]
                })
                .collect(),
            readout: [l, t, r, b],
            scale: self.arc.scale(),
        }
    }

    /// Read the charge and the throttle off the arc's rectangle.
    fn read(&mut self, part: &Frame) -> OverlayMiningLive {
        let c = self.local.charge(part);
        let hud = self
            .throttle
            .as_ref()
            .map(|r| r.read_hud(part, &self.local, c.shift));
        self.last_throttle = hud.and_then(|h| h.throttle);
        if let Some(h) = hud.filter(|h| h.mode != HudMode::Unknown) {
            self.mode = h.mode;
        }
        // Extraction mode shows the cargo gauge where the charge arc was:
        // read as a charge it put laser steps on the plate while the player
        // was collecting fragments (playtest 2026-12-09).
        let extraction = self.mode.is_extraction();
        let t = self
            .last_throttle
            .filter(|t| !extraction && t.score >= THROTTLE_SCORE)
            .map(|t| t.value);
        let charge = if extraction {
            self.charge = SteadyCharge::default();
            0.0
        } else {
            // The curve not on the arc (the HUD moved past the reach) reads
            // as nothing: taken like glare, the last charge stands.
            let read = if c.fit < ARC_FIT { 0.0 } else { c.share };
            self.charge.take(read, std::time::Instant::now())
        };
        if self.recent.len() == THROTTLE_RUN {
            self.recent.pop_front();
        }
        self.recent.push_back(t);
        OverlayMiningLive {
            charge,
            throttle: median(&self.recent),
            shift: [c.shift.0, c.shift.1],
            extraction,
        }
    }
}

/// When to search the whole frame for a panel while none is known.
struct Acquire {
    /// Scan reads between searches now.
    every: u32,
    /// Scan reads since the last search.
    since: u32,
}

impl Default for Acquire {
    /// Fresh: the first search on the next scan read.
    fn default() -> Self {
        Self {
            every: ACQUIRE_EVERY,
            since: ACQUIRE_EVERY - 1,
        }
    }
}

impl Acquire {
    /// One scan read without a known panel: whether it searches.
    fn due(&mut self) -> bool {
        self.since += 1;
        if self.since < self.every {
            return false;
        }
        self.since = 0;
        true
    }

    /// A search found nothing: wait longer for the next.
    fn missed(&mut self) {
        self.every = (self.every * 2).min(ACQUIRE_MAX);
    }
}

/// The median of the readings that read, once enough of them did.
fn median(recent: &VecDeque<Option<u8>>) -> Option<u8> {
    let mut v: Vec<u8> = recent.iter().flatten().copied().collect();
    if v.len() < THROTTLE_QUORUM {
        return None;
    }
    v.sort_unstable();
    Some(v[v.len() / 2])
}

/// What one tick's blocking work hands back.
#[derive(Default)]
struct Outcome {
    /// The scan panel as read, on a scan tick that had a frame.
    reading: Option<ScanReading>,
    /// The session's rock ended with this frame: another rock is on the
    /// panel, or none.
    rock_ended: bool,
    /// How long that read took, ms.
    read_ms: Option<f32>,
    /// A reading that didn't confirm, new since the last one kept: its key
    /// and the frame, to keep for labelling.
    unconfirmed: Option<(String, Frame)>,
    /// The arc traced anew this tick (or lost: the panel moved and no arc
    /// was found where it is now).
    arc: Option<Option<OverlayMiningArc>>,
    live: Option<OverlayMiningLive>,
    /// For a recording: the grab's time, the scan read's parts, the frames
    /// as the reader got them, the arc read's time and raw throttle.
    capture_ms: f32,
    phases: Option<mod_mining::Phases>,
    whole: Option<Frame>,
    part: Option<(svc_capture::Rect, Frame)>,
    live_ms: f32,
    throttle_raw: Option<mod_mining::Throttle>,
}

/// What one tick needs for its scan read.
struct ScanJob {
    search: Search,
    catalog: Arc<Catalog>,
    names: Arc<NameSet>,
    font: Option<Arc<Font>>,
    loadout: mod_mining::LoadoutInput,
    /// Hand back the frame of a reading that doesn't confirm, unless it
    /// reads as this (the key of the one kept last).
    keep_unless: Option<Option<String>>,
    /// Read with sc-screenscan's session instead of the old reader.
    screen: Option<Arc<ScreenReader>>,
    /// The search looks where the panel was last seen, not where it is
    /// tracked.
    probe: bool,
    /// The charge arc may be traced ([`arc_wanted`]).
    arc: bool,
}

/// The scan panel read from `whole` by the job's reader: the reading, its
/// time and parts, and whether the session's rock ended with this frame.
/// The session takes the frame and hands it back.
fn read_panel(
    job: &ScanJob,
    whole: &mut Option<Frame>,
) -> Option<(ScanReading, mod_mining::Phases, bool)> {
    let old = |whole: &Option<Frame>| {
        let (reading, phases) = mod_mining::read_scan_timed(
            whole.as_ref()?,
            &job.catalog,
            &job.names,
            Some(&job.loadout),
            job.search,
        );
        Some((reading, phases, false))
    };
    let Some(screen) = &job.screen else {
        return old(whole);
    };
    // Searching the whole frame costs the session a few hundred ms: where
    // the panel was last seen (not tracked now), the old reader's locator
    // (about 20 ms) says first whether it is back.
    if let Search::Near(spot) = job.search
        && job.probe
        && mod_mining::locate_panel(whole.as_ref()?, Search::Near(spot)).is_none()
    {
        return Some((
            ScanReading::default(),
            mod_mining::Phases {
                path: "probe",
                ..Default::default()
            },
            false,
        ));
    }
    let (frame, read) = screen.read(whole.take()?, job.loadout.clone());
    *whole = frame;
    // The frame back without a reading: the session has no reader for its
    // size (its layout's fonts or seat aren't found there), so the old
    // reader reads it.
    let Some(read) = read else {
        return old(whole);
    };
    let phases = mod_mining::Phases {
        path: match (read.read, read.cold) {
            (false, _) => "screenscan skipped",
            (true, true) => "screenscan cold",
            (true, false) => "screenscan",
        },
        total_ms: read.ms,
        ..Default::default()
    };
    Some((read.reading, phases, read.ended))
}

/// One tick's screen work: the scan read and the arc's (re)trace when it
/// is due, then the live read.
fn step(
    source: &mut Source,
    live: &mut Option<Live>,
    job: Option<ScanJob>,
    record: bool,
) -> Outcome {
    let mut out = Outcome::default();
    let region = live.as_ref().map(|l| l.region);
    let grabbed = std::time::Instant::now();
    let mut grab = source.grab(job.is_some(), region);
    out.capture_ms = grabbed.elapsed().as_secs_f32() * 1000.0;
    let mut keep: Option<String> = None;
    let scanned = job.is_some() && grab.whole.is_some();
    let read = job
        .as_ref()
        .and_then(|job| read_panel(job, &mut grab.whole));
    if let (Some(job), Some(whole), Some((reading, phases, ended))) =
        (job, grab.whole.as_ref(), read)
    {
        out.rock_ended = ended;
        out.read_ms = Some(phases.total_ms);
        out.phases = Some(phases);
        // The arc is traced on an upright frame (head tracking tilts the
        // panel; the trace follows screen rows).
        if let Some(spot) = reading.panel.filter(|s| s.angle == 0.0 && job.arc)
            && live.as_ref().is_none_or(|l| l.moved(&spot))
        {
            let old = live.take();
            let was = old.is_some();
            // A trace cut short (the separator broken up by the laser's
            // shake) is smaller than the HUD the panel says.
            let traced = ChargeArc::locate(whole, &spot).filter(|a| {
                let ratio = a.scale() / spot.scale;
                tracing::debug!(ratio, "overlay mining: arc against panel size");
                (ratio - 1.0).abs() <= ARC_SIZE_SLACK
            });
            let whole_arc = match traced {
                Some(a) => {
                    *KNOWN_ARC.lock().unwrap() = Some((spot, a.clone()));
                    Some(a)
                }
                None => known_arc(&spot),
            };
            *live = whole_arc.map(|arc| {
                // The digits are rendered once per HUD size.
                let px = mod_mining::THROTTLE_REF_PX * arc.scale();
                let throttle = match old.and_then(|l| l.throttle) {
                    Some(t) if (t.px() - px).abs() < 0.5 => Some(t),
                    _ => job
                        .font
                        .as_ref()
                        .and_then(|f| ThrottleReader::new(f, px))
                        .map(Arc::new),
                };
                Live::traced(arc, spot, throttle)
            });
            if live.is_some() || was {
                out.arc = Some(live.as_ref().map(Live::view));
            }
        }
        if let Some(kept) = job.keep_unless
            && reading.panel.is_some()
            && !accepted(&reading, false)
        {
            let k = key(&reading);
            if kept.as_ref() != Some(&k) {
                keep = Some(k);
            }
        }
        out.reading = Some(reading);
    }
    if let Some(l) = live.as_mut() {
        let cropped;
        let part = match (&grab.part, &grab.whole) {
            (Some((_, p)), _) if region == Some(l.region) => Some(p),
            // traced this tick: its rectangle from the whole frame
            (_, Some(w)) => {
                cropped = w.crop(l.region);
                Some(&cropped)
            }
            _ => None,
        };
        if let Some(p) = part {
            let read = std::time::Instant::now();
            out.live = Some(l.read(p));
            out.live_ms = read.elapsed().as_secs_f32() * 1000.0;
            out.throttle_raw = l.last_throttle;
            if record {
                out.part = Some((l.region, p.clone()));
            }
        }
    }
    if let Some(k) = keep {
        out.unconfirmed = match (&grab.whole, record) {
            (Some(w), true) => Some((k, w.clone())),
            _ => grab.whole.take().map(|f| (k, f)),
        };
    }
    if record && scanned {
        out.whole = grab.whole.take();
    }
    out
}

/// The seat gate's settings: read only in mining ships, and whether the
/// telemetry stream is opted into.
fn gate_settings(app: &AppHandle) -> (bool, bool) {
    let state = app.state::<AppState>();
    let s = state.settings.lock().unwrap();
    (s.overlay_mining.ships_only, s.telemetry_enabled)
}

/// Whether the seat rules reading out. `seat` as `telemetry::seat` gives
/// it. No stream while it is opted into is the main menu or a loading
/// screen (the game serves it from the loading screen on): nobody is
/// seated, and the plate said "Scan the rock" over the menu (playtest
/// 2026-12-09). With the opt-in off nothing can be ruled out.
fn seat_gates(
    seat: Option<Option<&str>>,
    stream_on: bool,
    rules_out: impl Fn(&str) -> bool,
) -> bool {
    match seat {
        None => stream_on,
        Some(None) => true,
        Some(Some(class)) => rules_out(class),
    }
}

/// What a panel that gave no reading to take holds, by its rows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    /// No rows: nothing is scanned (the panel's labels over zeros).
    Empty,
    /// Inert material only: the game's scan came back incomplete. Under
    /// server lag it shows 100 % inert and a wrong mass (2947 t for a rock
    /// of 8811 t, playtest 2026-12-09); scanning again fills it.
    Incomplete,
    /// Rows that add up to well under 100 %: the scan is still filling in.
    Filling,
    /// A whole scan the checks didn't confirm.
    Full,
}

/// A misread digit moves the rows' sum by a few percent at most; a scan
/// still filling in lacks whole rows.
const FILLING_BELOW: f32 = 90.0;

fn panel_state(r: &ScanReading) -> Panel {
    if r.rows.is_empty() {
        Panel::Empty
    } else if r.rows.iter().all(|w| w.inert) {
        Panel::Incomplete
    } else if r.rows.iter().all(|w| w.percent.is_some())
        && r.rows.iter().filter_map(|w| w.percent).sum::<f32>() < FILLING_BELOW
    {
        Panel::Filling
    } else {
        Panel::Full
    }
}

/// Whether a reading that wasn't taken shows another rock than the card's,
/// or none: a different number of rows (an empty panel has none, one still
/// filling in has fewer) or a row's percentage that differs. The mass and
/// the names are left out: they are what misreads.
fn another_rock(shown: &ScanReading, now: &ScanReading) -> bool {
    now.rows.len() != shown.rows.len()
        || now.rows.iter().zip(&shown.rows).any(
            |(a, b)| matches!((a.percent, b.percent), (Some(x), Some(y)) if (x - y).abs() > 0.005),
        )
}

/// Where the scan panel was last seen, kept across sessions.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct SavedSpot {
    x: f32,
    y: f32,
    scale: f32,
    angle: f32,
}

fn spot_path() -> std::path::PathBuf {
    app_kit::app_data_root()
        .join("mining")
        .join("overlay-panel.json")
}

fn load_spot() -> Option<PanelSpot> {
    let s: Option<SavedSpot> = app_kit::load_json(&spot_path());
    s.filter(|s| s.scale > 0.0).map(|s| PanelSpot {
        x: s.x,
        y: s.y,
        scale: s.scale,
        score: 0.0,
        parts: 0,
        angle: s.angle,
    })
}

fn save_spot(spot: &PanelSpot) {
    let s = SavedSpot {
        x: spot.x,
        y: spot.y,
        scale: spot.scale,
        angle: spot.angle,
    };
    if let Err(e) = app_kit::save_json(&spot_path(), &Some(s)) {
        tracing::debug!("overlay mining: the panel's spot not kept: {e}");
    }
}

/// Moved enough to write the kept spot again (the HUD sways a few px).
fn moved_far(a: &PanelSpot, b: &PanelSpot) -> bool {
    (a.x - b.x).abs() > 24.0
        || (a.y - b.y).abs() > 24.0
        || (a.scale - b.scale).abs() > 0.02
        || a.angle != b.angle
}

/// The last arc traced, and the panel spot it was traced from: the arc keeps
/// its place and size against the panel within a session, so a retrace that
/// fails (the separator washes out to white against a sunlit background,
/// 2026-11-25) takes it, moved as far as the panel moved.
static KNOWN_ARC: Mutex<Option<(PanelSpot, ChargeArc)>> = Mutex::new(None);

/// The known arc moved to the panel at `spot`, when the panel's size agrees.
fn known_arc(spot: &PanelSpot) -> Option<ChargeArc> {
    let known = KNOWN_ARC.lock().unwrap();
    let (at, arc) = known.as_ref()?;
    ((at.scale - spot.scale).abs() <= KNOWN_ARC_SCALE * spot.scale).then(|| {
        tracing::debug!("overlay mining: arc from the last trace");
        arc.translated(
            (spot.x - at.x).round() as i32,
            (spot.y - at.y).round() as i32,
        )
    })
}

/// How far the panel's scale may differ from the known arc's panel.
const KNOWN_ARC_SCALE: f32 = 0.03;

/// The fields a card is made from: a reading that repeats them needs no
/// new solve.
fn key(r: &ScanReading) -> String {
    let rows: Vec<String> = r
        .rows
        .iter()
        .map(|w| format!("{:?}{:?}{:?}{}", w.percent, w.element, w.quality, w.inert))
        .collect();
    format!(
        "{:?}{:?}{:?}{}",
        r.mass,
        r.resistance,
        r.instability,
        rows.join("/")
    )
}

/// A reading worth a card: every field read and confirmed by the checks,
/// as the Calculator takes a reading (a wrong value is worse than none).
/// `lenient` skips the checks: a recording's compression keeps the digits
/// under their confidence on every frame (debug stand-in only; the two
/// reads in a row still hold).
fn accepted(r: &ScanReading, lenient: bool) -> bool {
    (lenient || r.unsure.is_empty())
        && r.mass.is_some()
        && !r.rows.is_empty()
        && r.rows
            .iter()
            .all(|w| w.percent.is_some() && (w.inert || w.element.is_some()))
}

/// The arc's view moved into the overlay window (the game's picture may
/// start below its title bar).
fn on_overlay(mut arc: OverlayMiningArc) -> OverlayMiningArc {
    let (dx, dy) = crate::overlay::picture_offset();
    let (dx, dy) = (dx as f32, dy as f32);
    for p in &mut arc.points {
        p[0] += dx;
        p[1] += dy;
    }
    arc.readout[0] += dx;
    arc.readout[1] += dy;
    arc.readout[2] += dx;
    arc.readout[3] += dy;
    arc
}

async fn run(app: AppHandle) {
    let mut reader_built: Option<Reader> = None;
    let recorded = Recorded::from_env();
    let has_recorded = recorded.is_some();
    let lenient = matches!(recorded, Some(Recorded::Video { .. }));
    let mut source = Some(match recorded {
        Some(r) => Source::Recorded(r),
        None => Source::Game(None),
    });
    let mut live: Option<Live> = None;
    let mut hint: Option<PanelSpot> = None;
    // Where the panel was last seen: while it is away it is looked for
    // there on every scan read (about 20 ms), as it comes back in the same
    // place; the whole frame only as the backed-off fallback (a scan waited
    // over 10 s for it, 2026-11-25).
    // Kept across sessions: the first scan after a flight found it only
    // through the backed-off whole-frame search (up to a minute,
    // 2026-11-28); the HUD keeps its place between sessions.
    let mut last_seen: Option<PanelSpot> = (!has_recorded).then(load_spot).flatten();
    let (mut tick, mut misses) = (0u32, 0u32);
    let mut acquire = Acquire::default();
    let mut last: Option<String> = None;
    // The reading the card is of, and the reads in a row since that showed
    // another rock.
    let mut shown: Option<ScanReading> = None;
    let mut other = 0u32;
    // A reading the model check didn't place is shown only once a second
    // frame read the same: the reader reacts to where exactly it lands on
    // the panel, so one frame can misread a name or a digit the next gets
    // right. A placed one (its values agree with the rock model) at once.
    let mut pending: Option<String> = None;
    // Scan reads in a row that found the panel but nothing to take.
    let mut failing = 0u32;
    // When the rock shown (`last`) was read.
    let mut shown_at = 0.0f64;
    // The key of the unconfirmed reading kept last.
    let mut kept: Option<String> = None;
    let mut recorder = crate::overlay_record::Recorder::from_env();
    STATUS.lock().unwrap().recording = recorder.as_ref().map(|r| r.dir().display().to_string());
    let mut every = tokio::time::interval(TICK);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        every.tick().await;
        tick = tick.wrapping_add(1);
        let scan_tick = tick % SCAN_EVERY == 0;
        let showing = crate::overlay::showing();
        let debug = showing == Showing::Debug && has_recorded;
        let gated = match showing {
            Showing::Off | Showing::Waiting => true,
            // A stand-in reads its recording, or the game when it runs
            // (debug Always with no recording: the plates over the game).
            Showing::Debug => false,
            // By the stream: not seated in a vehicle, or in one without a
            // mining laser.
            Showing::Game => match gate_settings(&app) {
                (false, _) => false,
                (true, stream_on) => {
                    let seat = crate::telemetry::seat();
                    seat_gates(seat.as_ref().map(|s| s.as_deref()), stream_on, |class| {
                        reader_built
                            .as_ref()
                            .is_some_and(|r| r.ships.rules_out(class))
                    })
                }
            },
        };
        if gated {
            show_phase(&app, None);
            // The gate opening (seated in a mining ship) searches soon.
            acquire = Acquire::default();
            // No capture kept open while nothing reads it.
            if let Some(Source::Game(session)) = source.as_mut() {
                *session = None;
            }
            if scan_tick {
                misses += 1;
                if misses == CLEAR_AFTER {
                    last = None;
                    shown = None;
                    live = None;
                    show(&app, None);
                    show_arc(&app, None);
                }
            }
            continue;
        }
        // Over the game again (or for the first time): the phase as it was.
        if HUD.lock().unwrap().phase.is_none() {
            let phase = match last {
                Some(_) => OverlayMiningPhase::Shown { at: shown_at },
                None => OverlayMiningPhase::Look,
            };
            show_phase(&app, Some(phase));
        }
        let search = scan_tick
            .then(|| match hint {
                Some(h) => Some(Search::Near(h)),
                None if acquire.due() => Some(Search::Upright),
                None => last_seen.map(Search::Near),
            })
            .flatten();
        // Nothing to read this tick (a recording still plays on).
        if search.is_none() && live.is_none() && !debug {
            continue;
        }
        if search.is_some() && reader_built.is_none() {
            match reader(&app).await {
                Ok(r) => {
                    reader_built = Some(r);
                    set_problem(&app, None);
                }
                Err(e) => {
                    tracing::warn!("overlay mining: can't read scans: {e}");
                    set_problem(&app, Some(e));
                    continue;
                }
            }
        }
        if search.is_some()
            && let Some(r) = reader_built.as_mut()
            && screen_for_seat(&app, r).await
        {
            // Another HUD: the panel and the arc are looked for anew.
            live = None;
            hint = None;
            acquire = Acquire::default();
            *KNOWN_ARC.lock().unwrap() = None;
            show_arc(&app, None);
        }
        let job = match (search, reader_built.as_ref()) {
            (Some(search), Some(r)) => Some(ScanJob {
                search,
                catalog: r.catalog.clone(),
                names: r.names.clone(),
                font: r.font.clone(),
                loadout: crate::mining::load_state().current,
                // The game's frames only (a recording is already kept). The
                // session's readings are unsure until they settle: every
                // rock's first frames would be kept.
                keep_unless: (!debug && r.screen.is_none()).then(|| kept.clone()),
                screen: r.screen.clone(),
                probe: hint.is_none(),
                arc: arc_wanted(r),
            }),
            _ => None,
        };
        let (Some(mut src), mut lv) = (source.take(), live.take()) else {
            return;
        };
        let record = recorder.is_some();
        let done = tauri::async_runtime::spawn_blocking(move || {
            let out = step(&mut src, &mut lv, job, record);
            (src, lv, out)
        })
        .await;
        let Ok((src, lv, mut out)) = done else {
            tracing::warn!("overlay mining: the screen read stopped");
            return;
        };
        source = Some(src);
        live = lv;
        if let Some(arc) = out.arc.take() {
            show_arc(&app, arc.map(on_overlay));
        }
        if let Some(r) = recorder.as_mut() {
            record_tick(r, &mut out, search, live.as_ref());
        }
        if let Some(l) = out.live.clone() {
            show_live(&app, l);
        }
        let Some(reading) = out.reading else {
            continue;
        };
        // The session tells another rock (or none) from a misread itself: the
        // card goes at once instead of after OTHER_AFTER reads.
        if out.rock_ended && shown.is_some() {
            (last, shown, pending) = (None, None, None);
            other = 0;
            show(&app, None);
        }
        match reading.panel {
            Some(spot) => {
                hint = Some(spot);
                if !has_recorded && last_seen.is_none_or(|l| moved_far(&l, &spot)) {
                    save_spot(&spot);
                }
                last_seen = Some(spot);
                acquire = Acquire::default();
                misses = 0;
                let taken = accepted(&reading, debug && lenient);
                note_read(&app, taken, out.read_ms);
                if let Some((k, frame)) = out.unconfirmed.take() {
                    kept = Some(k);
                    keep_unconfirmed(frame, &reading);
                    STATUS.lock().unwrap().reads.kept += 1;
                }
                if !taken {
                    tracing::debug!(
                        unsure = ?reading.unsure,
                        mass = ?reading.mass,
                        rows = reading.rows.len(),
                        "overlay mining: reading not taken"
                    );
                    // Only a whole scan that doesn't confirm counts towards
                    // "can't read": an empty panel, a scan still filling in
                    // and the game's own incomplete scan aren't the reader
                    // failing (the plate said so of each, playtest
                    // 2026-12-09).
                    let state = panel_state(&reading);
                    failing = if state == Panel::Full { failing + 1 } else { 0 };
                    // The card's rock is no longer the one on the panel.
                    match shown.as_ref() {
                        Some(s) if another_rock(s, &reading) => other += 1,
                        _ => other = 0,
                    }
                    if other >= OTHER_AFTER {
                        (last, shown, pending) = (None, None, None);
                        other = 0;
                        failing = u32::from(state == Panel::Full);
                        show(&app, None);
                    }
                    if last.is_none() {
                        show_phase(
                            &app,
                            Some(match state {
                                Panel::Empty => OverlayMiningPhase::Look,
                                Panel::Incomplete => OverlayMiningPhase::Incomplete,
                                Panel::Full if failing >= UNREADABLE_AFTER => {
                                    OverlayMiningPhase::Unreadable
                                }
                                // a reading waiting for its second still is
                                _ => OverlayMiningPhase::Reading {
                                    agreed: u8::from(pending.is_some()),
                                },
                            }),
                        );
                    }
                    continue;
                }
                (failing, other) = (0, 0);
                let k = key(&reading);
                if last.as_ref() == Some(&k) {
                    continue;
                }
                let placed = reading.basis.is_some();
                if !placed && pending.as_ref() != Some(&k) {
                    pending = Some(k);
                    if last.is_none() {
                        show_phase(&app, Some(OverlayMiningPhase::Reading { agreed: 1 }));
                    }
                    continue;
                }
                pending = None;
                last = Some(k);
                shown = Some(reading.clone());
                let Some(r) = reader_built.as_ref() else {
                    continue;
                };
                let view = solve(r, reading).await;
                show(&app, Some(view));
                shown_at = now_ms();
                show_phase(&app, Some(OverlayMiningPhase::Shown { at: shown_at }));
            }
            None => {
                if search == Some(Search::Upright) {
                    acquire.missed();
                }
                misses += 1;
                if misses >= LOSE_AFTER {
                    hint = None;
                    if live.take().is_some() {
                        show_arc(&app, None);
                    }
                }
                if misses == CLEAR_AFTER {
                    last = None;
                    shown = None;
                    show(&app, None);
                }
                if last.is_none() {
                    failing = 0;
                    show_phase(&app, Some(OverlayMiningPhase::Look));
                }
            }
        }
    }
}

/// Hand one tick's reads to the recording: the scan read (its search, the
/// hint, the reading, the parts' times) and the arc read.
fn record_tick(
    r: &mut crate::overlay_record::Recorder,
    out: &mut Outcome,
    search: Option<Search>,
    live: Option<&Live>,
) {
    if let Some(phases) = out.phases.take() {
        let hint = match search {
            Some(Search::Near(h)) => Some(h),
            _ => None,
        };
        let size = out.whole.as_ref().map(|f| [f.width(), f.height()]);
        let panel = out.reading.as_ref().is_some_and(|x| x.panel.is_some());
        let line = serde_json::json!({
            "search": phases.path,
            "hint": hint,
            "frame_size": size,
            "capture_ms": out.capture_ms,
            "phases": phases,
            "reading": out.reading,
            // the model check reads with it: a replay needs the same
            "loadout": crate::mining::load_state().current,
        });
        r.scan(out.whole.take(), panel, line);
    }
    if let (Some(l), Some(view)) = (live, out.live.as_ref()) {
        let (rect, part) = match out.part.take() {
            Some((rect, part)) => (Some(rect), Some(part)),
            None => (None, None),
        };
        let raw = out
            .throttle_raw
            .map(|t| serde_json::json!({ "value": t.value, "score": t.score, "margin": t.margin }));
        let line = serde_json::json!({
            "region": rect.map(|x| [x.x, x.y, x.w, x.h]),
            "arc_scale": l.arc.scale(),
            "readout": l.local.readout((view.shift[0], view.shift[1])),
            "charge": view.charge,
            "shift": view.shift,
            "throttle_raw": raw,
            "throttle_shown": view.throttle,
            "extraction": view.extraction,
            "capture_ms": out.capture_ms,
            "live_ms": out.live_ms,
        });
        r.arc(part, line);
    }
}

/// Keep a frame whose reading didn't confirm, with the reading beside it
/// (mining/captures/overlay, newest 40): to label and train the reader on.
/// Off the tick: a PNG of the whole frame takes a few hundred ms.
fn keep_unconfirmed(frame: Frame, reading: &ScanReading) {
    let note = serde_json::to_string_pretty(reading).ok();
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::mining_capture::overlay_captures_dir();
        match crate::mining_capture::keep_in(&dir, &frame, note.as_deref()) {
            Ok(path) => {
                tracing::debug!(path = %path.display(), "overlay mining: kept an unconfirmed scan")
            }
            Err(e) => tracing::warn!("overlay mining: couldn't keep an unconfirmed scan: {e}"),
        }
    });
}

/// Solve the reading against the calculator's loadout, with your crew.
async fn solve(r: &Reader, reading: ScanReading) -> OverlayMiningView {
    let Some(rock) = reading.rock() else {
        return OverlayMiningView {
            reading: reading.into(),
            report: None,
            error: Some("the scan isn't fully read yet".into()),
        };
    };
    let state = crate::mining::load_state();
    let catalog = r.catalog.clone();
    let solved = tauri::async_runtime::spawn_blocking(move || {
        mod_mining::solve(&catalog, &state.current, &rock, &state.crew())
    })
    .await;
    let (report, error) = match solved {
        Ok(Ok(report)) => (Some(report.into()), None),
        Ok(Err(e)) => (None, Some(e.to_string())),
        Err(e) => (None, Some(e.to_string())),
    };
    OverlayMiningView {
        reading: reading.into(),
        report,
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_mining::ScanRow;

    fn reading() -> ScanReading {
        ScanReading {
            mass: Some(4205.0),
            rows: vec![
                ScanRow {
                    percent: Some(93.67),
                    element: Some("ice".into()),
                    quality: Some(561),
                    ..Default::default()
                },
                ScanRow {
                    percent: Some(6.33),
                    inert: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn acquiring_backs_off_while_no_panel_turns_up() {
        let mut a = Acquire::default();
        // the first scan read searches, then every 5th
        assert!(a.due());
        assert_eq!((0..5).filter(|_| a.due()).count(), 1);
        let mut gaps = Vec::new();
        for _ in 0..6 {
            a.missed();
            gaps.push(a.every);
        }
        assert_eq!(gaps, vec![10, 20, 40, 60, 60, 60]);
    }

    #[test]
    fn a_rock_is_its_name_and_mass() {
        let a: ScanReadingView = reading().into();
        let mut beam = reading();
        beam.resistance = Some(0.4);
        assert!(same_rock(&a, &beam.into()));
        let mut other = reading();
        other.mass = Some(4300.0);
        assert!(!same_rock(&a, &other.into()));
        let mut named = reading();
        named.rock_name = Some("ICE".into());
        assert!(!same_rock(&a, &named.into()));
        let mut unread = reading();
        unread.mass = None;
        let unread: ScanReadingView = unread.into();
        assert!(!same_rock(&unread, &unread.clone()));
    }

    #[test]
    fn takes_a_fully_confirmed_reading() {
        assert!(accepted(&reading(), false));
    }

    #[test]
    fn refuses_an_unsure_or_partial_reading() {
        let mut unsure = reading();
        unsure.unsure.push("mass".into());
        assert!(!accepted(&unsure, false));
        assert!(accepted(&unsure, true));
        let mut unnamed = reading();
        unnamed.rows[0].element = None;
        assert!(!accepted(&unnamed, true));
        let mut no_mass = reading();
        no_mass.mass = None;
        assert!(!accepted(&no_mass, true));
    }

    #[test]
    fn same_fields_same_key() {
        let a = reading();
        let mut b = reading();
        b.notes.push("read twice".into());
        assert_eq!(key(&a), key(&b));
        b.rows[0].quality = Some(562);
        assert_ne!(key(&a), key(&b));
    }

    #[test]
    fn only_listed_ships_without_a_laser_rule_mining_out() {
        let ships = Ships {
            listed: ["misc_prospector", "anvl_arrow"].map(String::from).into(),
            mining: ["misc_prospector"].map(String::from).into(),
            ..Default::default()
        };
        assert!(!ships.rules_out("MISC_Prospector"));
        assert!(ships.rules_out("ANVL_Arrow"));
        // A vehicle the data doesn't list isn't ruled out.
        assert!(!ships.rules_out("XNAA_SanTokYai_Unknown"));
    }

    #[test]
    fn an_edition_reads_with_the_layout_of_its_hull() {
        let cooked = [("DRAK_Golem", "golem.cga"), ("ARGO_MOLE", "mole.cga")];
        assert_eq!(
            hud_of("drak_golem", Some(&"x"), &cooked),
            Some("DRAK_Golem")
        );
        assert_eq!(
            hud_of("DRAK_Golem_OX", Some(&"golem.cga"), &cooked),
            Some("DRAK_Golem")
        );
        assert_eq!(hud_of("ARGO_ATLS_GEO", Some(&"atls.cga"), &cooked), None);
        assert_eq!(hud_of("ARGO_ATLS_GEO", None, &cooked), None);
        // two cooked ships on one hull: which HUD is not plain
        let shared = [("GRIN_ROC", "roc.cga"), ("GRIN_ROC_DS", "roc.cga")];
        assert_eq!(hud_of("GRIN_ROC_Edition", Some(&"roc.cga"), &shared), None);
    }

    #[test]
    fn the_seat_picks_the_hud_and_the_golem_stands_in() {
        let ships = Ships {
            listed: [
                "argo_mole",
                "argo_mole_carbon",
                "misc_arrastra",
                "anvl_arrow",
            ]
            .map(String::from)
            .into(),
            mining: ["argo_mole", "argo_mole_carbon", "misc_arrastra"]
                .map(String::from)
                .into(),
            huds: [
                ("argo_mole", "ARGO_MOLE"),
                ("argo_mole_carbon", "ARGO_MOLE"),
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .into(),
        };
        // no seat known: the Golem
        assert_eq!(ships.hud_ship(None), SHIP);
        assert_eq!(ships.hud_ship(Some("ARGO_MOLE")), "ARGO_MOLE");
        assert_eq!(ships.hud_ship(Some("ARGO_MOLE_Carbon")), "ARGO_MOLE");
        // a mining ship with no layout: itself, which the old reader reads
        assert_eq!(ships.hud_ship(Some("MISC_Arrastra")), "MISC_Arrastra");
        // not a mining ship, or one the data doesn't list: the Golem
        assert_eq!(ships.hud_ship(Some("ANVL_Arrow")), SHIP);
        assert_eq!(ships.hud_ship(Some("XNAA_Unknown")), SHIP);
    }

    #[test]
    fn no_stream_gates_only_while_the_stream_is_opted_into() {
        let never = |_: &str| false;
        // the main menu: opted in, nothing served yet
        assert!(seat_gates(None, true, never));
        // telemetry off: nothing can be ruled out
        assert!(!seat_gates(None, false, never));
        // on foot
        assert!(seat_gates(Some(None), true, never));
        assert!(!seat_gates(Some(Some("MISC_Prospector")), true, never));
        assert!(seat_gates(Some(Some("ANVL_Arrow")), true, |c| c == "ANVL_Arrow"));
    }

    #[test]
    fn a_panel_without_a_reading_says_what_it_holds() {
        let full = reading();
        assert_eq!(panel_state(&full), Panel::Full);
        let mut empty = reading();
        empty.rows.clear();
        assert_eq!(panel_state(&empty), Panel::Empty);
        // 19:53 on 2026-12-09: titanium by name, 100.00 % inert
        let mut inert = reading();
        inert.rows.remove(0);
        assert_eq!(panel_state(&inert), Panel::Incomplete);
        // two of three rows there yet: 13.62 + 2.68
        let mut filling = reading();
        filling.rows[0].percent = Some(13.62);
        filling.rows[1].percent = Some(2.68);
        assert_eq!(panel_state(&filling), Panel::Filling);
        // a misread digit is still a whole scan
        let mut misread = reading();
        misread.rows[0].percent = Some(91.67);
        assert_eq!(panel_state(&misread), Panel::Full);
    }

    #[test]
    fn another_rock_is_told_by_its_rows_not_its_mass() {
        let card = reading();
        // the same rock with its mass misread
        let mut misread = reading();
        misread.mass = misread.mass.map(|m| m + 60.0);
        assert!(!another_rock(&card, &misread));
        // an empty panel, and one still filling in
        let mut empty = reading();
        empty.rows.clear();
        assert!(another_rock(&card, &empty));
        let mut filling = reading();
        filling.rows.pop();
        assert!(another_rock(&card, &filling));
        // the next rock: the same ores, other shares
        let mut next = reading();
        if let Some(p) = next.rows[0].percent.as_mut() {
            *p += 1.77;
        }
        assert!(another_rock(&card, &next));
    }

    #[test]
    fn a_charge_that_vanishes_is_held_then_let_go() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut c = SteadyCharge::default();
        assert_eq!(c.take(0.0, at(0)), 0.0);
        assert_eq!(c.take(0.62, at(125)), 0.62);
        // glare: zeros between real reads keep the last charge
        assert_eq!(c.take(0.0, at(250)), 0.62);
        assert_eq!(c.take(0.0, at(1500)), 0.62);
        assert_eq!(c.take(0.64, at(1625)), 0.64);
        // the rock cracked: nothing for two seconds is nothing
        assert_eq!(c.take(0.0, at(2000)), 0.64);
        assert_eq!(c.take(0.0, at(4100)), 0.0);
        assert_eq!(c.take(0.0, at(4200)), 0.0);
        // a small charge may drain to nothing between reads
        assert_eq!(c.take(0.06, at(5000)), 0.06);
        assert_eq!(c.take(0.0, at(5125)), 0.0);
    }

    #[test]
    fn the_throttle_is_the_median_once_enough_read() {
        let run = |v: &[Option<u8>]| median(&v.iter().copied().collect());
        assert_eq!(run(&[Some(59), None, Some(60)]), None);
        assert_eq!(
            run(&[Some(59), None, Some(60), Some(12), Some(59)]),
            Some(59)
        );
        assert_eq!(run(&[Some(20), Some(21), Some(22)]), Some(21));
    }

    #[test]
    fn the_mining_layer_is_on_by_default() {
        let old: crate::settings::AppSettings =
            serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert_eq!(old.overlay_layers, vec![LAYER.to_string()]);
    }

    #[test]
    fn old_settings_get_both_plates_and_keep_the_overlay_beside() {
        let old: crate::settings::AppSettings =
            serde_json::from_str(r#"{"overlay_enabled": true}"#).unwrap();
        assert!(old.overlay_keep_beside);
        let m = old.overlay_mining;
        assert!(m.rock && m.live && m.ships_only);
        assert!(m.rock_facts.iter().any(|f| f == "steps"));
        assert!(!m.rock_facts.iter().any(|f| f == "composition"));
        assert_eq!(m.live_facts, vec!["charge", "bar", "next"]);
    }
}
