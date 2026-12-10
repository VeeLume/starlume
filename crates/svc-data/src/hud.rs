//! The mining HUD's layout, as sc-screenscan's scan reader places the scan
//! panel from it: a ship's HUD cards and their elements, cooked from the
//! game data ([`Hud::cook_from`]) and kept as JSON in the build's
//! directory, so it goes with the build when that is pruned or wiped.
//!
//! **Cooked in the load's parse.** The load waterfall cooks it from the
//! DataCore it has just parsed, before that is dropped ([`cook_in_load`]):
//! no parse of its own. It is a file beside the cooked snapshot, not part
//! of it, so the snapshot's schema doesn't change and a build whose
//! snapshot is already there loads as before; such a build has no layout
//! until [`DataService::cook_mining_hud`] makes one, a one-off parse
//! through svc-data's own path (its install, its parse lock, its
//! big-stack thread, the extract snapshot when there is one). The shell
//! starts that only while the game isn't running.
//!
//! A failed layout cook costs the load nothing: it logs, and the overlay
//! reads with its old reader.
//!
//! sc-screenscan never finds an install here: the install, the open
//! `Data.p4k` and the DataCore are all handed to it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Instant;

use anyhow::{Context, anyhow};
use sc_holotable::asset::{AssetConfig, AssetData, AssetSource, Datacore};
use sc_holotable::install::{Channel, Installation};
pub use sc_screenscan::Hud;

use crate::{DataService, InstallRef, LOADER_STACK_SIZE, cache};

/// The ship whose HUD layout the load cooks: the Golem's is the one the
/// scan reader is measured on.
pub const MINING_HUD_SHIP: &str = "DRAK_Golem";

/// Names the stored layout after the sc-screenscan pin that cooked it: a
/// pin whose cook changes (its private `COOK` stamp) must not read an old
/// file whose shape still parses. Change it with the pin.
const STAMP: &str = "screenscan-f30a8b0";

/// Every stored layout's name starts so, whatever its stamp.
const PREFIX: &str = "mining-hud-";

fn safe(ship: &str) -> String {
    ship.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn file(dir: &Path, ship: &str) -> PathBuf {
    dir.join(format!("{PREFIX}{STAMP}-{}.json", safe(ship)))
}

/// Writes `hud` as `ship`'s layout in `dir`, and drops that ship's layouts
/// of other stamps: no reader will take them again.
fn save(dir: &Path, ship: &str, hud: &Hud) -> anyhow::Result<()> {
    let path = file(dir, ship);
    app_kit::save_json(&path, hud).with_context(|| format!("writing {}", path.display()))?;
    drop_other_stamps(dir, ship);
    Ok(())
}

fn drop_other_stamps(dir: &Path, ship: &str) {
    let keep = file(dir, ship);
    let tail = format!("-{}.json", safe(ship));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for p in entries.flatten().map(|e| e.path()) {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(PREFIX) && name.ends_with(&tail) && p != keep {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// The install as sc-holotable describes it, from the install's own
/// folder: the channel the shell named, else the folder's name.
fn installation(install: &InstallRef) -> anyhow::Result<Installation> {
    let root = install
        .p4k_path
        .parent()
        .ok_or_else(|| anyhow!("{} has no folder", install.p4k_path.display()))?;
    match Channel::from_str_loose(&install.channel_key) {
        Some(channel) => Installation::from_parts(channel, root),
        None => Installation::from_root(root),
    }
    .with_context(|| format!("reading the install at {}", root.display()))
}

/// The vertical FOV the player set on the slider, from the install's
/// profile (`attributes.xml`, as the game last saved it). A seat may
/// render more: [`Hud::rendered_fov`].
pub fn player_fov(install: &InstallRef) -> anyhow::Result<f32> {
    installation(install)?
        .profile()
        .context("reading the profile")?
        .fov
        .ok_or_else(|| anyhow!("the profile sets no FOV"))
}

/// [`Hud::cook_from`] over game data already open. A panic in it is an
/// error like any other: the layout must never take the load down with it.
fn cook_layout(
    install: &InstallRef,
    assets: &AssetSource,
    datacore: &Datacore,
    ship: &str,
) -> anyhow::Result<Hud> {
    let installation = installation(install)?;
    catch_unwind(AssertUnwindSafe(|| {
        Hud::cook_from(&installation, assets, datacore, ship)
    }))
    .map_err(|_| anyhow!("the HUD layout cook panicked"))?
    .map_err(|e| anyhow!("{e}"))
}

/// The load waterfall's step: cook the mining HUD's layout from the
/// DataCore the load parsed, while it is still alive. Logs a failure and
/// carries on; a layout already kept for the build is left alone.
pub(crate) fn cook_in_load(
    dir: &Path,
    install: &InstallRef,
    assets: &AssetSource,
    datacore: &Datacore,
) {
    let ship = MINING_HUD_SHIP;
    if file(dir, ship).exists() {
        return;
    }
    let started = Instant::now();
    match cook_layout(install, assets, datacore, ship).and_then(|hud| save(dir, ship, &hud)) {
        Ok(()) => tracing::info!(
            ship,
            elapsed_ms = started.elapsed().as_millis(),
            "mining HUD layout cooked in the load"
        ),
        Err(e) => tracing::warn!("the mining HUD layout wasn't cooked: {e:#}"),
    }
}

impl DataService {
    /// The layout of `ship`'s HUD (record name, `DRAK_Golem`) for the
    /// install's build, from its file. **Never parses**; `None` until the
    /// load or [`Self::cook_mining_hud`] has written it.
    pub fn mining_hud(&self, install: &InstallRef, ship: &str) -> Option<Hud> {
        let bytes = std::fs::read(file(&self.build_dir(install), ship)).ok()?;
        serde_json::from_slice(&bytes)
            .inspect_err(|e| tracing::warn!("the mining HUD layout doesn't read: {e}"))
            .ok()
    }

    /// Cook `ship`'s HUD layout for a build whose load didn't (its
    /// snapshot was already there) and keep it: one DataCore parse, from
    /// the build's extract snapshot when it has one, else from the p4k; a
    /// minute or two. Blocking: the shell runs it in `spawn_blocking`.
    /// Returns the kept layout without cooking when it is already there.
    pub fn cook_mining_hud(&self, install: &InstallRef, ship: &str) -> anyhow::Result<Hud> {
        let lock = Arc::clone(
            self.parse_locks
                .lock()
                .unwrap()
                .entry(install.build_key())
                .or_default(),
        );
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hud) = self.mining_hud(install, ship) {
            return Ok(hud);
        }
        let dir = self.build_dir(install);
        let started = Instant::now();
        let (for_dir, for_install, for_ship) = (dir.clone(), install.clone(), ship.to_string());
        let hud = on_loader_thread(move || parse_and_cook(&for_dir, &for_install, &for_ship))?;
        save(&dir, ship, &hud)?;
        tracing::info!(
            ship,
            build = %hud.build,
            elapsed_ms = started.elapsed().as_millis(),
            "mining HUD layout cooked on its own parse"
        );
        Ok(hud)
    }
}

/// The DataCore as the waterfall gets it (the extract snapshot, else a
/// live parse), the layout cooked from it, the DataCore dropped.
fn parse_and_cook(dir: &Path, install: &InstallRef, ship: &str) -> anyhow::Result<Hud> {
    // The layout reads the hull, the seats and the fonts from the archive
    // itself, so it is opened either way.
    let assets = AssetSource::open(&install.p4k_path)
        .with_context(|| format!("opening {}", install.p4k_path.display()))?;
    let datacore = match cache::try_load_extract(dir, install) {
        Some((_, datacore)) => datacore,
        None => {
            let data = AssetData::extract(&assets, &AssetConfig::standard())
                .context("AssetData::extract")?;
            Datacore::parse(&assets, &data).context("Datacore::parse")?
        }
    };
    let hud = cook_layout(install, &assets, &datacore, ship);
    drop(datacore);
    hud
}

/// `f` on a big-stack thread, as the waterfall runs (the record builders'
/// decoders overflow the default stack, see the crate docs).
fn on_loader_thread<T: Send + 'static>(
    f: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("starlume-hud-cook".into())
        .stack_size(LOADER_STACK_SIZE)
        .spawn(move || {
            let _ = tx.send(f());
        })
        .context("spawning the HUD cook thread")?;
    rx.recv()
        .map_err(|_| anyhow!("the HUD cook thread stopped"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_the_pin_and_a_safe_ship() {
        let f = file(Path::new("b"), "DRAK_Golem");
        assert_eq!(
            f.file_name().unwrap().to_str().unwrap(),
            "mining-hud-screenscan-f30a8b0-DRAK_Golem.json"
        );
        let odd = file(Path::new("b"), "../x y");
        assert_eq!(
            odd.file_name().unwrap().to_str().unwrap(),
            "mining-hud-screenscan-f30a8b0-___x_y.json"
        );
    }

    #[test]
    fn nothing_kept_reads_as_none_without_parsing() {
        let tmp = tempfile::tempdir().unwrap();
        let service = DataService::new(tmp.path().to_path_buf());
        let install = InstallRef {
            channel_key: "live".into(),
            p4k_path: tmp.path().join("Data.p4k"),
            build_id: "b".into(),
            version: "4.10.2-live.12881860".into(),
        };
        assert!(service.mining_hud(&install, "DRAK_Golem").is_none());
    }

    #[test]
    fn a_layout_of_another_stamp_goes_when_a_new_one_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let old = dir.join("mining-hud-screenscan-d7a22a8-DRAK_Golem.json");
        let other_ship = dir.join("mining-hud-screenscan-d7a22a8-MISC_Prospector.json");
        let unrelated = dir.join("foundations.cook");
        let path = file(dir, "DRAK_Golem");
        for p in [&old, &other_ship, &unrelated, &path] {
            std::fs::write(p, b"{}").unwrap();
        }
        drop_other_stamps(dir, "DRAK_Golem");
        assert!(!old.exists());
        assert!(other_ship.exists() && unrelated.exists() && path.exists());
    }
}
