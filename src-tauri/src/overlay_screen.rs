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
//! **The layout.** svc-data keeps the Golem HUD's layout per build
//! ([`svc_data::DataService::mining_hud`], never a parse). The data load
//! cooks it from its own parse; a build whose snapshot was there before
//! has none, and gets it from a one-off parse through svc-data
//! ([`svc_data::DataService::cook_mining_hud`], a minute or two) started in
//! the background, once per run, as a data-load activity, and only while
//! the game isn't running: after the startup warm when the mining layer is
//! on ([`warm`]), else when the layer first reads. Until it lands the old
//! reader reads.
//!
//! **The view.** The HUD is placed at the 65° stand-in by default;
//! `STARLUME_SCAN_VIEW=player` places it at the player's own view (the FOV
//! from the install's profile, the ship's measured eye correction), a
//! debug switch while that is measured.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use mod_mining::Catalog;
use mod_mining::hud::screen::{Inputs, SHIP, ScanView, Screen, ScreenRead};
use svc_capture::Frame;
use svc_data::InstallRef;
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
}

impl ScreenReader {
    fn start(inputs: Inputs, catalog: Arc<Catalog>) -> Option<Self> {
        let (tx, rx) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("starlume-scan-reader".into())
            .spawn(move || {
                // a reader per frame size: the window resized, another one
                let mut screen: Option<Screen> = None;
                for job in rx {
                    let size = (job.frame.width(), job.frame.height());
                    if screen.as_ref().is_none_or(|s| s.size() != size) {
                        screen = Screen::new(&inputs, size.0, size.1)
                            .inspect_err(|e| {
                                tracing::warn!("overlay mining: no scan reader for {size:?}: {e}")
                            })
                            .ok();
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
            }),
            Err(e) => {
                tracing::warn!("overlay mining: the scan reader's thread didn't start: {e}");
                None
            }
        }
    }

    /// Reads `frame`, captured now; the frame comes back with the reading
    /// (no reading: the thread is gone; no frame either: it went with it).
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
/// A cook landed: the worker builds the reader on its next try.
static COOKED: AtomicBool = AtomicBool::new(false);

/// Whether a layout cooked since the worker last looked.
pub(crate) fn cooked() -> bool {
    COOKED.swap(false, Ordering::Relaxed)
}

/// The session for `install`, when its build's layout is kept; else the
/// layout's cook is started and `None` returned. Blocking (font parse,
/// template renders): call it off the async runtime.
pub(crate) fn reader_for(
    app: &AppHandle,
    install: &InstallRef,
    index: &std::path::Path,
    catalog: Arc<Catalog>,
) -> Option<ScreenReader> {
    let data = app.state::<AppState>().data.clone();
    let Some(hud) = data.mining_hud(install, SHIP) else {
        start_cook(app, install);
        return None;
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
        build = %inputs.hud().build,
        view = ?inputs.scan_view(),
        "overlay mining: reading scans with sc-screenscan"
    );
    ScreenReader::start(inputs, catalog)
}

/// Cook the layout for the default install's build when the mining layer
/// will read with the session and the build has none: its snapshot was
/// there before the load cooked layouts (the startup warm: the layout's
/// parse waits on the build's parse lock, so it never runs beside the
/// waterfall's).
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
    if app
        .state::<AppState>()
        .data
        .mining_hud(install, SHIP)
        .is_none()
    {
        start_cook(app, install);
    }
}

/// How old a game-running answer may be for the cook's start: the shared
/// check, so a recent scan by the log watcher or the telemetry worker
/// answers.
const RUNNING_MAX_AGE: Duration = Duration::from_secs(10);

/// Starts the layout's own parse, unless one has started this run or the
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
            tracing::info!("overlay mining: the HUD layout's parse waits until the game is closed");
            COOKING.store(false, Ordering::Relaxed);
            return;
        }
        let _activity = Activity::start(
            &app,
            ActivityKind::DataLoad,
            Some(&install.channel_key),
            "Mining HUD layout",
        )
        .stage("Parsing DataCore…");
        let data = app.state::<AppState>().data.clone();
        match data.cook_mining_hud(&install, SHIP) {
            Ok(_) => COOKED.store(true, Ordering::Relaxed),
            Err(e) => tracing::warn!("overlay mining: the HUD layout wasn't cooked: {e:#}"),
        }
    });
}
