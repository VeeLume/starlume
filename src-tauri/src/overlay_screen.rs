//! The overlay's scan reader by default: sc-screenscan's session
//! (`mod_mining::hud::screen`). The old reader stays beside it, for a build
//! whose HUD layout isn't cooked yet and as the debug switch's other side
//! ([`wanted`]). On the 2026-12-09 recording (443 labelled frames,
//! `mod-mining/examples/screen_replay`) no value the session settled on
//! was wrong, against 115 wrong values on the old reader's cards; each
//! frame's own read is right more often on every kind of value.
//!
//! The session follows one rock over the frames it is fed and borrows the
//! HUD layout it was built from, so it lives on a thread of its own
//! ([`ScreenReader`]) for as long as the overlay's worker keeps it: frames
//! go in, readings come back, and the frame is handed back for the arc
//! trace and the recorder.
//!
//! **The layout.** svc-data keeps a HUD layout per mining ship and build
//! ([`svc_data::DataService::mining_hud`], never a parse); the worker picks
//! the ship (the seat's, else the Golem) and the session is built from that
//! ship's layout, one session at a time. The data load cooks the layouts
//! from its own parse; a build whose snapshot was there before lacks them,
//! and gets every missing one from one parse through svc-data
//! ([`svc_data::DataService::cook_mining_huds`], a minute or two) started
//! in the background, once per run, as a data-load activity, and only
//! while the game isn't running: after the startup warm when the mining
//! layer is on ([`warm`]), else when the layer first reads. Until it lands
//! the old reader reads. So it does for a ship whose cook failed (svc-data
//! remembers it), a ship with no layout to cook, and one whose layout
//! places no panel that can be read (the ROC's card is edge-on in the
//! data): each is logged once a run. A session that builds no reader for
//! the frame's size (a layout whose fonts aren't found) hands its frames
//! back unread, and the old reader reads them.
//!
//! **Checked.** Only the Golem at 2560x1440 is checked against the game
//! (the 2026-12-09 recording). Other ships and sizes read as the Golem
//! does, unmarked on the overlay; the app's Overlay page says what is
//! checked. The charge arc is traced only where the layout puts it
//! against the panel as on the Golem ([`ScreenReader::arc`]).
//!
//! **The view.** The HUD is placed at the 65° stand-in by default;
//! `STARLUME_SCAN_VIEW=player` places it at the player's own view (the FOV
//! from the install's profile, the ship's measured eye correction), a
//! debug switch while that is measured.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use mod_mining::Catalog;
use mod_mining::hud::screen::{Inputs, ScanView, Screen, ScreenRead};
use svc_capture::Frame;
use svc_data::hud::MINING_HUD_SHIPS;
use svc_data::{DataService, InstallRef};
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::activity::{Activity, ActivityKind};

/// Which reader reads the scan panel when `STARLUME_SCAN_READER` doesn't
/// say (`screenscan` or `old`): a debug switch, not a setting.
const NEW_BY_DEFAULT: bool = true;

/// Whether the session reads the scan panel.
pub(crate) fn wanted() -> bool {
    match std::env::var("STARLUME_SCAN_READER").as_deref() {
        Ok("screenscan") | Ok("new") => true,
        Ok("old") => false,
        _ => NEW_BY_DEFAULT,
    }
}

/// One frame for the reader's thread.
struct Job {
    frame: Frame,
    at: Duration,
    loadout: mod_mining::LoadoutInput,
    reply: mpsc::Sender<(Frame, Option<ScreenRead>)>,
}

/// The session on its thread. Dropping it ends the thread.
pub(crate) struct ScreenReader {
    tx: mpsc::Sender<Job>,
    started: Instant,
    arc: bool,
}

impl ScreenReader {
    fn start(inputs: Inputs, catalog: Arc<Catalog>) -> Option<Self> {
        let arc = inputs.arc_fits();
        let (tx, rx) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("starlume-scan-reader".into())
            .spawn(move || {
                // a reader per frame size: the window resized, another one;
                // a size it didn't build for isn't tried again (the frames
                // go back unread, to the old reader)
                let mut screen: Option<Screen> = None;
                let mut failed: Option<(u32, u32)> = None;
                for job in rx {
                    let size = (job.frame.width(), job.frame.height());
                    if screen.as_ref().is_none_or(|s| s.size() != size) && failed != Some(size) {
                        screen = Screen::new(&inputs, size.0, size.1)
                            .inspect_err(|e| {
                                tracing::warn!("overlay mining: no scan reader for {size:?}: {e}")
                            })
                            .ok();
                        failed = screen.is_none().then_some(size);
                    }
                    let read = screen
                        .as_mut()
                        .map(|s| s.read(job.frame.as_raw(), job.at, &catalog, Some(&job.loadout)));
                    let _ = job.reply.send((job.frame, read));
                }
            });
        match spawned {
            Ok(_) => Some(Self {
                tx,
                started: Instant::now(),
                arc,
            }),
            Err(e) => {
                tracing::warn!("overlay mining: the scan reader's thread didn't start: {e}");
                None
            }
        }
    }

    /// Whether the charge arc is traced from this session's panel spot:
    /// the layout puts it against the panel as on the Golem, which the
    /// spot and the tracer are measured on. Elsewhere the arc stays off
    /// rather than trace something else.
    pub(crate) fn arc(&self) -> bool {
        self.arc
    }

    /// Reads `frame`, captured now; the frame comes back with the reading
    /// (no reading: no reader built for the frame's size, or the thread is
    /// gone; no frame either: it went with it).
    pub(crate) fn read(
        &self,
        frame: Frame,
        loadout: mod_mining::LoadoutInput,
    ) -> (Option<Frame>, Option<ScreenRead>) {
        let (reply, rx) = mpsc::channel();
        let job = Job {
            frame,
            at: self.started.elapsed(),
            loadout,
            reply,
        };
        if let Err(mpsc::SendError(job)) = self.tx.send(job) {
            return (Some(job.frame), None);
        }
        match rx.recv() {
            Ok((frame, read)) => (Some(frame), read),
            Err(_) => (None, None),
        }
    }
}

/// A layout cook already started this run (it is tried once, unless the
/// game held it back).
static COOKING: AtomicBool = AtomicBool::new(false);
/// A cook landed layouts: the worker builds the reader on its next try.
static COOKED: AtomicBool = AtomicBool::new(false);

/// Whether a layout cooked since the worker last looked.
pub(crate) fn cooked() -> bool {
    COOKED.swap(false, Ordering::Relaxed)
}

/// What a ship's layout allows for the build.
#[derive(Debug, PartialEq)]
enum Plan {
    /// Kept: the session reads.
    Read(svc_data::hud::Hud),
    /// Not cooked yet: the cook is started, the old reader reads meanwhile.
    Cook,
    /// None to be had for this build: its cook failed, or the ship has no
    /// layout to cook. The old reader reads.
    Old(&'static str),
}

fn plan(data: &DataService, install: &InstallRef, ship: &str) -> Plan {
    if let Some(hud) = data.mining_hud(install, ship) {
        Plan::Read(hud)
    } else if !MINING_HUD_SHIPS.contains(&ship) {
        Plan::Old("no HUD layout is cooked for it")
    } else if data.mining_hud_failed(install, ship) {
        Plan::Old("its HUD layout didn't cook for this build")
    } else {
        Plan::Cook
    }
}

/// The ships whose old-reader fallback was logged this run.
static LOGGED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn log_once(ship: &str, why: &str) {
    if LOGGED.lock().unwrap().insert(ship.to_string()) {
        tracing::warn!("overlay mining: {ship}: {why}; the old reader reads");
    }
}

/// The session for `ship`'s HUD (record name) on `install`, when the
/// build's layout of it is kept and places a panel; else the old reader
/// reads (`None`), after starting the cook when the layout is only
/// missing. Blocking (font parse, template renders): call it off the async
/// runtime.
pub(crate) fn reader_for(
    app: &AppHandle,
    install: &InstallRef,
    index: &std::path::Path,
    catalog: Arc<Catalog>,
    ship: &str,
) -> Option<ScreenReader> {
    let data = app.state::<AppState>().data.clone();
    let hud = match plan(&data, install, ship) {
        Plan::Read(hud) => hud,
        Plan::Cook => {
            start_cook(app, install);
            return None;
        }
        Plan::Old(why) => {
            log_once(ship, why);
            return None;
        }
    };
    let fonts = svc_data::read_p4k_file(&install.p4k_path, Some(index), svc_data::HUD_FONTS);
    let config = svc_data::read_p4k_file(&install.p4k_path, Some(index), svc_data::HUD_FONT_CONFIG);
    let locale = svc_data::active_locale(&install.p4k_path, Some(index));
    let (movie, (locale, _)) = match (fonts, locale) {
        (Ok(m), Ok(l)) => (m, l),
        (Err(e), _) | (_, Err(e)) => {
            tracing::warn!("overlay mining: the scan reader's fonts or texts: {e:#}");
            return None;
        }
    };
    let mut inputs = Inputs::new(hud, &movie, config.ok().as_deref(), &locale, &catalog)
        .inspect_err(|e| tracing::warn!("overlay mining: the scan reader: {e}"))
        .ok()?;
    if !inputs.places_panel() {
        log_once(ship, "its HUD layout places no scan panel that can be read");
        return None;
    }
    if ScanView::player_wanted() {
        match svc_data::hud::player_fov(install).map_err(|e| format!("{e:#}")) {
            Ok(fov) => {
                if let Err(e) = inputs.use_player_view(fov) {
                    tracing::warn!(
                        "overlay mining: no player view, the stand-in places the HUD: {e}"
                    );
                }
            }
            Err(e) => {
                tracing::warn!("overlay mining: no player FOV, the stand-in places the HUD: {e}")
            }
        }
    }
    tracing::info!(
        ship = %inputs.hud().ship,
        build = %inputs.hud().build,
        view = ?inputs.scan_view(),
        arc = inputs.arc_fits(),
        "overlay mining: reading scans with sc-screenscan"
    );
    ScreenReader::start(inputs, catalog)
}

/// Cook the layouts for the default install's build when the mining layer
/// will read with the session and the build lacks some: its snapshot was
/// there before the load cooked them (the startup warm: the layouts' parse
/// waits on the build's parse lock, so it never runs beside the
/// waterfall's). A ship whose cook failed isn't missing: no parse for it.
pub(crate) fn warm(app: &AppHandle, install: &InstallRef) {
    let layer = {
        let s = app.state::<AppState>().settings.lock().unwrap().clone();
        s.overlay_enabled
            && s.overlay_layers
                .iter()
                .any(|l| l == crate::overlay_mining::LAYER)
    };
    if !layer || !wanted() {
        return;
    }
    if !app
        .state::<AppState>()
        .data
        .missing_mining_huds(install)
        .is_empty()
    {
        start_cook(app, install);
    }
}

/// How old a game-running answer may be for the cook's start: the shared
/// check, so a recent scan by the log watcher or the telemetry worker
/// answers.
const RUNNING_MAX_AGE: Duration = Duration::from_secs(10);

/// Starts the layouts' own parse, unless one has started this run or the
/// game is running: several GB and a minute or two of every core are not
/// taken from the game. A skipped start is tried again the next time the
/// layer's worker starts, or at the next startup.
fn start_cook(app: &AppHandle, install: &InstallRef) {
    if COOKING.swap(true, Ordering::Relaxed) {
        return;
    }
    let (app, install) = (app.clone(), install.clone());
    tauri::async_runtime::spawn_blocking(move || {
        if svc_discovery::process::game_running_recent(RUNNING_MAX_AGE) {
            tracing::info!("overlay mining: the HUD layouts' parse waits until the game is closed");
            COOKING.store(false, Ordering::Relaxed);
            return;
        }
        let _activity = Activity::start(
            &app,
            ActivityKind::DataLoad,
            Some(&install.channel_key),
            "Mining HUD layouts",
        )
        .stage("Parsing DataCore…");
        let data = app.state::<AppState>().data.clone();
        match data.cook_mining_huds(&install) {
            Ok(cook) if !cook.cooked.is_empty() => COOKED.store(true, Ordering::Relaxed),
            Ok(_) => {}
            Err(e) => tracing::warn!("overlay mining: the HUD layouts weren't cooked: {e:#}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service() -> (tempfile::TempDir, DataService, InstallRef) {
        let tmp = tempfile::tempdir().unwrap();
        let service = DataService::new(tmp.path().to_path_buf());
        let install = InstallRef {
            channel_key: "live".into(),
            p4k_path: tmp.path().join("Data.p4k"),
            build_id: "b".into(),
            version: "4.10.2-live.12881860".into(),
        };
        (tmp, service, install)
    }

    #[test]
    fn a_missing_layout_is_cooked_while_the_old_reader_reads() {
        let (_tmp, data, install) = service();
        assert_eq!(plan(&data, &install, "ARGO_MOLE"), Plan::Cook);
        assert_eq!(
            plan(&data, &install, mod_mining::hud::screen::SHIP),
            Plan::Cook
        );
    }

    #[test]
    fn a_ship_without_a_layout_to_cook_reads_with_the_old_reader() {
        let (_tmp, data, install) = service();
        assert!(matches!(
            plan(&data, &install, "ARGO_ATLS_GEO"),
            Plan::Old(_)
        ));
    }
}
