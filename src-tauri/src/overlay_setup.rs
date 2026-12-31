//! The overlay per ship: which ship the player sits in, so that the overlay
//! takes that ship's places, and the player's own pictures of the game, on
//! which the Overlay page arranges them. A picture has the shape of the
//! player's screen and shows what their cockpit covers.
//!
//! **Gate.** The ship is a memory read of the telemetry stream (its opt-in);
//! without it the base places hold everywhere. Pictures stay in the app's data
//! folder; nothing here touches the network.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use svc_capture::Frame;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;

const EVENT: &str = "overlay:ship";
/// The picture for every ship without its own; no ship's class starts so.
const BASE: &str = "_every";

static SHIP: Mutex<Option<String>> = Mutex::new(None);

/// The class of the ship whose places hold now (`DRAK_Golem`); `None`: the
/// base ones.
pub(crate) fn ship() -> Option<String> {
    SHIP.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The ship as it is now (catch-up for the overlay page).
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_ship() -> Option<String> {
    ship()
}

/// Take over the seat the telemetry has: called on its real changes and when
/// the stream ends. Off the seat, and without a stream, the base places hold.
pub(crate) fn follow_seat(app: &AppHandle) {
    let now = crate::telemetry::seat().flatten();
    {
        let mut ship = SHIP.lock().unwrap_or_else(|e| e.into_inner());
        if *ship == now {
            return;
        }
        ship.clone_from(&now);
    }
    let _ = app.emit(EVENT, now);
}

/// A picture of the game the player gave the Overlay page.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct OverlayPicture {
    /// The ship's class; `None`: for every ship without its own.
    pub ship: Option<String>,
    /// Local path, for `convertFileSrc`.
    pub path: String,
    /// Its size in px: the shape of the player's screen.
    pub width: u32,
    pub height: u32,
    /// When it was given, Unix ms: tells a new one from the one before.
    pub at: f64,
}

fn dir() -> PathBuf {
    app_kit::app_data_root().join("overlay").join("pictures")
}

/// Let the webview read the pictures (the asset protocol's scope is empty in
/// tauri.conf.json).
pub(crate) fn allow_pictures(app: &AppHandle) {
    let dir = dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = app.asset_protocol_scope().allow_directory(&dir, false) {
        tracing::warn!("overlay pictures not readable by the page: {e}");
    }
}

/// The file of a ship's picture. A class names a file, so it is checked.
fn file(dir: &Path, ship: Option<&str>) -> Result<PathBuf, AppError> {
    let plain = |c: &str| {
        !c.is_empty()
            && !c.starts_with('_')
            && (c.chars()).all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    match ship {
        Some(class) if !plain(class) => {
            Err(AppError::Internal(format!("not a ship's class: {class}")))
        }
        ship => Ok(dir.join(format!("{}.jpg", ship.unwrap_or(BASE)))),
    }
}

fn pictures(dir: &Path) -> Vec<OverlayPicture> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut all: Vec<_> = files
        .flatten()
        .filter_map(|f| {
            let path = f.path();
            let stem = (path.extension()? == "jpg").then(|| path.file_stem())??;
            let ship = stem.to_str()?;
            let at = f.metadata().ok()?.modified().ok()?;
            let at = at.duration_since(std::time::UNIX_EPOCH).ok()?;
            let (width, height) = Frame::size_of(&path).ok()?;
            Some(OverlayPicture {
                ship: (ship != BASE).then(|| ship.to_string()),
                path: path.to_string_lossy().into_owned(),
                width,
                height,
                at: at.as_millis() as f64,
            })
        })
        .collect();
    all.sort_by(|a, b| a.ship.cmp(&b.ship));
    all
}

/// The pictures there are.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_pictures() -> Vec<OverlayPicture> {
    pictures(&dir())
}

/// The game as it is now (a dev build: the program its overlay follows).
fn look() -> Result<Frame, AppError> {
    let seen = match crate::overlay::stand_in() {
        Some(exe) => svc_capture::Session::open_exe(&exe).and_then(|mut s| s.frame()),
        None => svc_capture::capture_game(),
    };
    seen.map_err(|e| AppError::Config(e.to_string()))
}

async fn keep(
    ship: Option<String>,
    frame: impl FnOnce() -> Result<Frame, AppError> + Send + 'static,
) -> Result<Vec<OverlayPicture>, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = dir();
        let file = file(&dir, ship.as_deref())?;
        let jpeg = frame()?.to_jpeg();
        std::fs::create_dir_all(&dir)?;
        app_kit::atomic_write(&file, &jpeg)?;
        Ok(pictures(&dir))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

/// Take a picture of the game now, for a ship or (`None`) for all without
/// their own. It replaces the one before.
#[tauri::command]
#[specta::specta]
pub(crate) async fn overlay_picture_take(
    ship: Option<String>,
) -> Result<Vec<OverlayPicture>, AppError> {
    keep(ship, look).await
}

/// Use a screenshot file likewise. A copy is kept; the file stays as it is.
#[tauri::command]
#[specta::specta]
pub(crate) async fn overlay_picture_use(
    ship: Option<String>,
    path: String,
) -> Result<Vec<OverlayPicture>, AppError> {
    keep(ship, move || {
        Frame::open(Path::new(&path)).map_err(|e| AppError::Config(e.to_string()))
    })
    .await
}

/// Take a picture away again: the ship then has that of every ship, and those
/// the example.
#[tauri::command]
#[specta::specta]
pub(crate) fn overlay_picture_remove(
    ship: Option<String>,
) -> Result<Vec<OverlayPicture>, AppError> {
    let dir = dir();
    match std::fs::remove_file(file(&dir, ship.as_deref())?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(pictures(&dir)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_goes_by_its_ship() {
        let dir = Path::new("pictures");
        let name = |ship| file(dir, ship).map(|f| f.file_name().unwrap().to_owned());
        assert_eq!(name(None).unwrap(), "_every.jpg");
        assert_eq!(name(Some("DRAK_Golem")).unwrap(), "DRAK_Golem.jpg");
        for bad in ["", "_every", "..", "a/b", "a\\b", "C:x", "a.b"] {
            assert!(name(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn lists_what_is_there() {
        let dir = tempfile::tempdir().unwrap();
        assert!(pictures(&dir.path().join("none")).is_empty());
        let wide = Frame::from_rgba(64, 12, vec![200; 64 * 12 * 4]).unwrap();
        for f in ["_every.jpg", "DRAK_Golem.jpg"] {
            std::fs::write(dir.path().join(f), wide.to_jpeg()).unwrap();
        }
        for f in ["notes.txt", "broken.jpg"] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let seen: Vec<_> = (pictures(dir.path()).into_iter())
            .map(|p| (p.ship, p.width, p.height))
            .collect();
        assert_eq!(seen, [(None, 64, 12), (Some("DRAK_Golem".into()), 64, 12)]);
    }
}
