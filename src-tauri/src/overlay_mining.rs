//! The overlay's mining layer (decision 01a20c94, layer 1): reads the
//! game's SCAN RESULTS panel by itself and puts how to crack the rock over
//! the game.
//!
//! **What runs, and when.** A worker exists only while the overlay is on
//! with this layer, and does nothing while the overlay isn't over the game
//! (tabbed out, game closed). Over the game it ticks once a second:
//! - with the telemetry stream read, only while you sit in a ship whose
//!   stock loadout carries a mining laser (`telemetry::seat`; a vehicle
//!   the data doesn't list isn't ruled out); without the stream, every
//!   tick;
//! - a panel found once is looked for again only around where it was
//!   (`mod_mining::Search::Near`: about 0.04 s when it's gone, 0.3 s with
//!   every field read);
//! - with no panel known, the whole frame is searched upright every
//!   [`ACQUIRE_EVERY`] ticks (about 0.8 s when there is none).
//!
//! A reading every check confirmed, read the same in two frames in a row
//! (its fields changed since the card) is solved against the calculator's
//! loadout, as the Calculator does, and pushed to the overlay page
//! ([`OVERLAY_MINING_EVENT`]); [`overlay_mining_state`] is the catch-up for
//! a page that mounts later. The panel gone for [`CLEAR_AFTER`] ticks
//! clears the card.
//!
//! **Memory.** The worker keeps the mining catalog and the HUD names it
//! reads with (a few MB), not the cooked game data: that is evicted again
//! after the catalog is built while the main window is hidden ("cooked data
//! is evictable", CLAUDE.md).
//!
//! **Debug.** Over a dev build's stand-in (`overlay_debug`), frames come
//! from the PNGs in `STARLUME_OVERLAY_FRAMES` (a folder of screenshots),
//! each held for [`DEBUG_HOLD`] ticks, and the telemetry gate is skipped.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mod_mining::{Catalog, NameSet, PanelSpot, ScanReading, Search};
use svc_capture::Frame;
use tauri::{AppHandle, Emitter, Manager};

use crate::AppState;
use crate::mining::MiningReportView;
use crate::mining_capture::ScanReadingView;
use crate::overlay::Showing;

pub(crate) const LAYER: &str = "mining";
pub(crate) const OVERLAY_MINING_EVENT: &str = "overlay:mining";

const TICK: Duration = Duration::from_secs(1);
/// Ticks between whole-frame searches while no panel is known.
const ACQUIRE_EVERY: u32 = 5;
/// Ticks without the panel before it is searched for anew.
const LOSE_AFTER: u32 = 3;
/// Ticks without the panel before the card goes.
const CLEAR_AFTER: u32 = 6;
/// Ticks each recorded frame is shown in debug mode.
const DEBUG_HOLD: u32 = 4;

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

struct Worker {
    task: tauri::async_runtime::JoinHandle<()>,
}

static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
/// The card shown now, for a page that mounts after it was pushed.
static SHOWN: Mutex<Option<OverlayMiningView>> = Mutex::new(None);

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
    *SHOWN.lock().unwrap() = view.clone();
    let _ = app.emit(OVERLAY_MINING_EVENT, view);
}

/// What a reading is read with, built once per worker.
struct Reader {
    catalog: Arc<Catalog>,
    names: Arc<NameSet>,
    ships: Ships,
}

/// The player vehicles by class name (lower case), and those whose stock
/// loadout carries a mining laser.
#[derive(Default)]
struct Ships {
    listed: HashSet<String>,
    mining: HashSet<String>,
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
        for e in &cooked.ships.listed {
            let name = e.record_name.to_ascii_lowercase();
            if let Some((_, v)) = cooked.ships.by_record_name(&e.record_name)
                && carries(&v.stock, &lasers)
            {
                ships.mining.insert(name.clone());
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
}

async fn reader(app: &AppHandle) -> Result<Reader, String> {
    // The reader's learned data (built on this machine, not shipped).
    match mod_mining::load_scan_data(&crate::mining_capture::scan_data_path()) {
        Ok(true) => {}
        Ok(false) => return Err("the HUD reader's data isn't on this machine".into()),
        Err(e) => return Err(format!("the HUD reader's data couldn't be read: {e}")),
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
    let catalog = Arc::new(catalog);
    let for_names = catalog.clone();
    let names = tauri::async_runtime::spawn_blocking(move || {
        crate::mining_capture::name_set(&install, &index, &for_names)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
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
        ships,
    })
}

/// Frames from a folder of screenshots, in name order, round and round.
struct Recorded {
    files: Vec<PathBuf>,
    next: usize,
    held: u32,
    frame: Option<Frame>,
}

impl Recorded {
    fn from_env() -> Option<Self> {
        if !cfg!(debug_assertions) {
            return None;
        }
        let dir = std::env::var_os("STARLUME_OVERLAY_FRAMES")?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
            .collect();
        files.sort();
        (!files.is_empty()).then_some(Self {
            files,
            next: 0,
            held: 0,
            frame: None,
        })
    }

    fn frame(&mut self) -> Option<Frame> {
        if self.frame.is_none() || self.held >= DEBUG_HOLD {
            let path = &self.files[self.next % self.files.len()];
            self.next += 1;
            self.held = 0;
            self.frame = Frame::open(path).ok();
            tracing::debug!(file = %path.display(), "overlay mining: recorded frame");
        }
        self.held += 1;
        self.frame.clone()
    }
}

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
fn accepted(r: &ScanReading) -> bool {
    r.unsure.is_empty()
        && r.mass.is_some()
        && !r.rows.is_empty()
        && r.rows
            .iter()
            .all(|w| w.percent.is_some() && (w.inert || w.element.is_some()))
}

async fn run(app: AppHandle) {
    let mut reader_built: Option<Reader> = None;
    let mut recorded = Recorded::from_env();
    let mut hint: Option<PanelSpot> = None;
    let (mut tick, mut misses) = (0u32, 0u32);
    let mut last: Option<String> = None;
    // A reading shown only once a second frame read the same: the reader
    // reacts to where exactly it lands on the panel, so one frame can
    // misread a name or a digit the next gets right.
    let mut pending: Option<String> = None;
    loop {
        tokio::time::sleep(TICK).await;
        tick = tick.wrapping_add(1);
        let showing = crate::overlay::showing();
        let debug = showing == Showing::Debug && recorded.is_some();
        let gated = match showing {
            Showing::Off | Showing::Waiting => true,
            Showing::Debug => !debug,
            // By the stream: not seated in a vehicle, or in one without a
            // mining laser. No stream: nothing is ruled out.
            Showing::Game => match crate::telemetry::seat() {
                None => false,
                Some(None) => true,
                Some(Some(class)) => reader_built
                    .as_ref()
                    .is_some_and(|r| r.ships.rules_out(&class)),
            },
        };
        if gated {
            misses += 1;
            if misses == CLEAR_AFTER {
                last = None;
                show(&app, None);
            }
            continue;
        }
        let search = match hint {
            Some(h) => Search::Near(h),
            None if tick % ACQUIRE_EVERY == 0 => Search::Upright,
            None => continue,
        };
        if reader_built.is_none() {
            match reader(&app).await {
                Ok(r) => reader_built = Some(r),
                Err(e) => {
                    tracing::warn!("overlay mining: can't read scans: {e}");
                    continue;
                }
            }
        }
        let Some(r) = reader_built.as_ref() else {
            continue;
        };
        let frame = if debug {
            recorded.as_mut().and_then(Recorded::frame)
        } else {
            None
        };
        let (catalog, names) = (r.catalog.clone(), r.names.clone());
        let loadout = crate::mining::load_state().current;
        let read = tauri::async_runtime::spawn_blocking(move || {
            let frame = match frame {
                Some(f) => f,
                None => svc_capture::capture_game().ok()?,
            };
            Some(mod_mining::read_scan_in(
                &frame,
                &catalog,
                &names,
                Some(&loadout),
                search,
            ))
        })
        .await;
        let Ok(Some(reading)) = read else {
            continue;
        };
        match reading.panel {
            Some(spot) => {
                hint = Some(spot);
                misses = 0;
                if !accepted(&reading) {
                    continue;
                }
                let k = key(&reading);
                if last.as_ref() == Some(&k) {
                    continue;
                }
                if pending.as_ref() != Some(&k) {
                    pending = Some(k);
                    continue;
                }
                pending = None;
                last = Some(k);
                let view = solve(&app, r, reading).await;
                show(&app, Some(view));
            }
            None => {
                misses += 1;
                if misses >= LOSE_AFTER {
                    hint = None;
                }
                if misses == CLEAR_AFTER {
                    last = None;
                    show(&app, None);
                }
            }
        }
    }
}

/// Solve the reading against the calculator's loadout, with your crew.
async fn solve(_app: &AppHandle, r: &Reader, reading: ScanReading) -> OverlayMiningView {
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
    fn takes_a_fully_confirmed_reading() {
        assert!(accepted(&reading()));
    }

    #[test]
    fn refuses_an_unsure_or_partial_reading() {
        let mut unsure = reading();
        unsure.unsure.push("mass".into());
        assert!(!accepted(&unsure));
        let mut unnamed = reading();
        unnamed.rows[0].element = None;
        assert!(!accepted(&unnamed));
        let mut no_mass = reading();
        no_mass.mass = None;
        assert!(!accepted(&no_mass));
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
        };
        assert!(!ships.rules_out("MISC_Prospector"));
        assert!(ships.rules_out("ANVL_Arrow"));
        // A vehicle the data doesn't list isn't ruled out.
        assert!(!ships.rules_out("XNAA_SanTokYai_Unknown"));
    }

    #[test]
    fn the_mining_layer_is_on_by_default() {
        let old: crate::settings::AppSettings =
            serde_json::from_str(r#"{"online_enabled": false}"#).unwrap();
        assert_eq!(old.overlay_layers, vec![LAYER.to_string()]);
    }
}
