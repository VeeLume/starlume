//! The mining HUD's layout, as sc-screenscan's scan reader places the scan
//! panel from it: a ship's HUD cards and their elements, cooked from the
//! game data ([`Hud::cook`]) and kept as JSON in the build's directory, so
//! it goes with the build when that is pruned or wiped.
//!
//! **Its own parse.** sc-screenscan cooks from a DataCore it parses itself
//! (it offers no cook from one already parsed), so this is a second parse
//! beside [`DataService::load`]'s. It therefore runs only on demand, for
//! the one consumer that needs it (the overlay's scan reader), never in
//! the shared load waterfall: a user without that consumer never pays for
//! it. Per build it runs once ("parse only on build change": a missing
//! snapshot is its only trigger); [`DataService::mining_hud`] never parses.
//! It holds the build's parse lock, so it never overlaps the waterfall's
//! parse, and like it runs on a big-stack thread.
//!
//! sc-screenscan reads the *primary* install (`discover_primary`); the cook
//! refuses an install that isn't it, so a layout is never filed under
//! another build's key.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use anyhow::{Context, anyhow};
pub use sc_screenscan::Hud;

use crate::{DataService, InstallRef, LOADER_STACK_SIZE};

/// Names the stored layout after the sc-screenscan pin that cooked it: a
/// pin whose cook changes (its `COOK` stamp) must not read an old file
/// whose shape still parses. Change it with the pin.
const STAMP: &str = "screenscan-d7a22a8";

fn file(dir: &Path, ship: &str) -> PathBuf {
    let ship: String = ship
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    dir.join(format!("mining-hud-{STAMP}-{ship}.json"))
}

/// The same file, by its path (Windows paths compare without case).
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .to_lowercase()
    };
    norm(a) == norm(b)
}

impl DataService {
    /// The layout of `ship`'s HUD (record name, `DRAK_Golem`) for the
    /// install's build, from its file. **Never parses**; `None` until
    /// [`Self::cook_mining_hud`] has written it.
    pub fn mining_hud(&self, install: &InstallRef, ship: &str) -> Option<Hud> {
        let bytes = std::fs::read(file(&self.build_dir(install), ship)).ok()?;
        serde_json::from_slice(&bytes)
            .inspect_err(|e| tracing::warn!("the mining HUD layout doesn't read: {e}"))
            .ok()
    }

    /// Cook `ship`'s HUD layout for the install's build and keep it: a
    /// DataCore parse, a minute or two. Blocking: the shell runs it in
    /// `spawn_blocking`. Returns the kept layout without cooking when it
    /// is already there.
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
        let primary = sc_holotable::install::discover_primary()
            .map_err(|e| anyhow!("finding the primary install: {e}"))?;
        if !same_path(&primary.data_p4k(), &install.p4k_path) {
            return Err(anyhow!(
                "the mining HUD layout cooks from the primary install ({}) only",
                primary.data_p4k().display()
            ));
        }
        let dir = self.build_dir(install);
        // sc-screenscan's own cache: only for the cook's duration.
        let scratch = dir.join("screenscan-cook");
        let started = std::time::Instant::now();
        let hud = cook_on_thread(ship.to_string(), scratch.clone())?;
        let _ = std::fs::remove_dir_all(&scratch);
        let path = file(&dir, ship);
        app_kit::save_json(&path, &hud).with_context(|| format!("writing {}", path.display()))?;
        tracing::info!(
            ship,
            build = %hud.build,
            elapsed_ms = started.elapsed().as_millis(),
            "mining HUD layout cooked"
        );
        Ok(hud)
    }
}

/// [`Hud::cook`] on a big-stack thread (the DataCore's record decoder
/// overflows the default stack, see the crate docs).
fn cook_on_thread(ship: String, cache: PathBuf) -> anyhow::Result<Hud> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("starlume-hud-cook".into())
        .stack_size(LOADER_STACK_SIZE)
        .spawn(move || {
            let cooked = Hud::cook(&ship, &cache).map_err(|e| anyhow!("{e}"));
            let _ = tx.send(cooked);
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
            "mining-hud-screenscan-d7a22a8-DRAK_Golem.json"
        );
        let odd = file(Path::new("b"), "../x y");
        assert_eq!(
            odd.file_name().unwrap().to_str().unwrap(),
            "mining-hud-screenscan-d7a22a8-___x_y.json"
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
}
