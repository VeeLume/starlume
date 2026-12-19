//! The mining HUD's layouts, as sc-screenscan's scan reader places the scan
//! panel from them: a ship's HUD cards and their elements, cooked from the
//! game data ([`Hud::cook_from`]) and kept as JSON in the build's
//! directory, so they go with the build when that is pruned or wiped. One
//! file per ship of [`MINING_HUD_SHIPS`].
//!
//! **Cooked in the load's parse.** The load waterfall cooks them from the
//! DataCore it has just parsed, before that is dropped ([`cook_in_load`]):
//! no parse of its own. They are files beside the cooked snapshot, not part
//! of it, so the snapshot's schema doesn't change and a build whose
//! snapshot is already there loads as before; such a build lacks the
//! layouts until [`DataService::cook_mining_huds`] makes them, one parse
//! for every missing ship through svc-data's own path (its install, its
//! parse lock, its big-stack thread, the extract snapshot when there is
//! one). The shell starts that only while the game isn't running.
//!
//! **A ship that fails** is remembered for the build and the pin (a
//! `.failed` file beside the layouts): it is not tried again until either
//! changes, so a ship the build doesn't cook never costs a parse per start.
//! A failed cook costs the load nothing: it logs, and the overlay reads
//! with its old reader.
//!
//! sc-screenscan never finds an install here: the install, the open
//! `Data.p4k` and the DataCore are all handed to it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use sc_holotable::asset::{AssetConfig, AssetData, AssetSource, Datacore};
use sc_holotable::install::{Channel, Installation};
pub use sc_screenscan::Hud;

use crate::{DataService, InstallRef, LOADER_STACK_SIZE, cache};

/// The ship whose HUD layout reads when nothing names another: the Golem's
/// is the one the scan reader is measured on.
pub const MINING_HUD_SHIP: &str = "DRAK_Golem";

/// The mining ships whose HUD layouts are cooked, by record name: the ships
/// that carry a mining laser and a scan panel. A list here rather than one
/// derived from the ship data, because the layouts are cooked from the
/// DataCore before the load builds its ship index, and the fallback parse
/// builds none. Base hulls only: every cook builds sc-holotable's item and
/// vehicle indexes anew (seconds each), and an edition that shares its
/// base's hull is read with the base's layout (the shell resolves it from
/// the ship index). The ROC and ROC_DS are left out: the data places their
/// scan card edge-on, so a layout of theirs reads nothing, and the old
/// reader reads them.
pub const MINING_HUD_SHIPS: &[&str] =
    &[MINING_HUD_SHIP, "ARGO_MOLE", "GAMA_Hyun", "MISC_Prospector"];

/// The sc-screenscan rev the root `Cargo.toml` pins, which names the stored
/// layouts: a pin whose cook changes (its private `COOK` stamp) must not
/// read an old file whose shape still parses. It moves with the pin, and
/// `the_stamp_follows_the_pin` fails until it does.
const SCREENSCAN_PIN: &str = "bd25a50";

/// Every stored layout's name starts so, whatever its stamp.
const PREFIX: &str = "mining-hud-";

/// A ship's layout file.
const KEPT: &str = "json";
/// The mark of a ship whose cook failed (the error inside).
const FAILED: &str = "failed";

fn safe(ship: &str) -> String {
    ship.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn named(dir: &Path, ship: &str, ext: &str) -> PathBuf {
    dir.join(format!(
        "{PREFIX}screenscan-{SCREENSCAN_PIN}-{}.{ext}",
        safe(ship)
    ))
}

fn file(dir: &Path, ship: &str) -> PathBuf {
    named(dir, ship, KEPT)
}

/// Writes `hud` as `ship`'s layout in `dir`, and drops that ship's other
/// files (other stamps, a failure mark): no reader will take them again.
fn save(dir: &Path, ship: &str, hud: &Hud) -> anyhow::Result<()> {
    let path = file(dir, ship);
    app_kit::save_json(&path, hud).with_context(|| format!("writing {}", path.display()))?;
    drop_others(dir, ship, &path);
    Ok(())
}

/// Remembers that `ship` doesn't cook for this build and pin.
fn mark_failed(dir: &Path, ship: &str, error: &str) {
    let path = named(dir, ship, FAILED);
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, error)) {
        tracing::warn!("the failed HUD layout of {ship} isn't remembered: {e}");
        return;
    }
    drop_others(dir, ship, &path);
}

fn drop_others(dir: &Path, ship: &str, keep: &Path) {
    let tails = [KEPT, FAILED].map(|ext| format!("-{}.{ext}", safe(ship)));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for p in entries.flatten().map(|e| e.path()) {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(PREFIX) && tails.iter().any(|t| name.ends_with(t)) && p != keep {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Whether `ship`'s cook failed for this build and pin.
fn failed(dir: &Path, ship: &str) -> bool {
    named(dir, ship, FAILED).exists()
}

/// The ships of [`MINING_HUD_SHIPS`] with neither a layout nor a failure
/// kept in `dir`: what a cook would still try.
fn missing(dir: &Path) -> Vec<&'static str> {
    MINING_HUD_SHIPS
        .iter()
        .copied()
        .filter(|s| !file(dir, s).exists() && !failed(dir, s))
        .collect()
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
    installation: &Installation,
    assets: &AssetSource,
    datacore: &Datacore,
    ship: &str,
) -> anyhow::Result<Hud> {
    catch_unwind(AssertUnwindSafe(|| {
        Hud::cook_from(installation, assets, datacore, ship)
    }))
    .map_err(|_| anyhow!("the HUD layout cook panicked"))?
    .map_err(|e| anyhow!("{e}"))
}

/// What one cook of the mining HUD layouts did.
#[derive(Debug, Default)]
pub struct HudCook {
    /// The ships whose layouts are kept now.
    pub cooked: Vec<String>,
    /// The ships that didn't cook, with why.
    pub failed: Vec<(String, String)>,
    /// The cooks alone, without the parse.
    pub elapsed: Duration,
}

/// Cooks `ships`' layouts from game data already open, each on its own: a
/// ship that fails is remembered and the next is cooked. Each layout is
/// written and dropped before the next is cooked.
fn cook_each(
    dir: &Path,
    install: &InstallRef,
    assets: &AssetSource,
    datacore: &Datacore,
    ships: &[&str],
) -> HudCook {
    let started = Instant::now();
    let mut out = HudCook::default();
    let installation = match installation(install) {
        Ok(i) => i,
        Err(e) => {
            // The install, not the ships: nothing is remembered.
            let e = format!("{e:#}");
            out.failed = ships.iter().map(|s| (s.to_string(), e.clone())).collect();
            return out;
        }
    };
    for &ship in ships {
        let one = Instant::now();
        match cook_layout(&installation, assets, datacore, ship) {
            Ok(hud) => match save(dir, ship, &hud) {
                Ok(()) => {
                    tracing::debug!(
                        ship,
                        elapsed_ms = one.elapsed().as_millis(),
                        "HUD layout cooked"
                    );
                    out.cooked.push(ship.to_string());
                }
                // A write that failed is no failure of the ship's.
                Err(e) => out.failed.push((ship.to_string(), format!("{e:#}"))),
            },
            Err(e) => {
                let e = format!("{e:#}");
                mark_failed(dir, ship, &e);
                out.failed.push((ship.to_string(), e));
            }
        }
    }
    out.elapsed = started.elapsed();
    out
}

fn log_cook(cook: &HudCook, how: &str) {
    for (ship, e) in &cook.failed {
        tracing::warn!("the mining HUD layout of {ship} wasn't cooked: {e}");
    }
    tracing::info!(
        cooked = ?cook.cooked,
        failed = cook.failed.len(),
        elapsed_ms = cook.elapsed.as_millis(),
        "mining HUD layouts cooked {how}"
    );
}

/// The load waterfall's step: cook the mining HUD layouts the build lacks
/// from the DataCore the load parsed, while it is still alive. Logs a
/// failure and carries on.
pub(crate) fn cook_in_load(
    dir: &Path,
    install: &InstallRef,
    assets: &AssetSource,
    datacore: &Datacore,
) {
    let ships = missing(dir);
    if ships.is_empty() {
        return;
    }
    log_cook(
        &cook_each(dir, install, assets, datacore, &ships),
        "in the load",
    );
}

impl DataService {
    /// The layout of `ship`'s HUD (record name, `DRAK_Golem`) for the
    /// install's build, from its file. **Never parses**; `None` until the
    /// load or [`Self::cook_mining_huds`] has written it, or when its cook
    /// failed ([`Self::mining_hud_failed`]).
    pub fn mining_hud(&self, install: &InstallRef, ship: &str) -> Option<Hud> {
        let bytes = std::fs::read(file(&self.build_dir(install), ship)).ok()?;
        serde_json::from_slice(&bytes)
            .inspect_err(|e| tracing::warn!("the mining HUD layout of {ship} doesn't read: {e}"))
            .ok()
    }

    /// Whether `ship`'s layout failed to cook for the install's build: it
    /// is not tried again for it.
    pub fn mining_hud_failed(&self, install: &InstallRef, ship: &str) -> bool {
        failed(&self.build_dir(install), ship)
    }

    /// The ships of [`MINING_HUD_SHIPS`] whose layouts a cook would still
    /// make for the install's build. Never parses.
    pub fn missing_mining_huds(&self, install: &InstallRef) -> Vec<&'static str> {
        missing(&self.build_dir(install))
    }

    /// Cook the HUD layouts a build's load didn't (its snapshot was
    /// already there): every missing ship from one DataCore parse, from
    /// the build's extract snapshot when it has one, else from the p4k; a
    /// minute or two. Blocking: the shell runs it in `spawn_blocking`.
    /// Nothing missing: no parse.
    pub fn cook_mining_huds(&self, install: &InstallRef) -> anyhow::Result<HudCook> {
        let lock = Arc::clone(
            self.parse_locks
                .lock()
                .unwrap()
                .entry(install.build_key())
                .or_default(),
        );
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.build_dir(install);
        let ships = missing(&dir);
        if ships.is_empty() {
            return Ok(HudCook::default());
        }
        let (for_dir, for_install) = (dir.clone(), install.clone());
        let cook = on_loader_thread(move || parse_and_cook(&for_dir, &for_install, &ships))?;
        log_cook(&cook, "on their own parse");
        Ok(cook)
    }
}

/// The DataCore as the waterfall gets it (the extract snapshot, else a
/// live parse), the layouts cooked from it, the DataCore dropped.
fn parse_and_cook(dir: &Path, install: &InstallRef, ships: &[&str]) -> anyhow::Result<HudCook> {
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
    let cook = cook_each(dir, install, &assets, &datacore, ships);
    drop(datacore);
    Ok(cook)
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
            format!("mining-hud-screenscan-{SCREENSCAN_PIN}-DRAK_Golem.json")
        );
        let odd = file(Path::new("b"), "../x y");
        assert_eq!(
            odd.file_name().unwrap().to_str().unwrap(),
            format!("mining-hud-screenscan-{SCREENSCAN_PIN}-___x_y.json")
        );
    }

    /// The stamp is the pin: moving the pin in the root manifest without
    /// moving [`SCREENSCAN_PIN`] fails here.
    #[test]
    fn the_stamp_follows_the_pin() {
        let manifest = include_str!("../../../Cargo.toml");
        let line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("sc-screenscan ="))
            .expect("the sc-screenscan pin in the root Cargo.toml");
        let rev = line
            .split("rev = \"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("a rev on the sc-screenscan pin");
        assert_eq!(rev, SCREENSCAN_PIN, "move SCREENSCAN_PIN with the pin");
    }

    fn install(dir: &Path) -> InstallRef {
        InstallRef {
            channel_key: "live".into(),
            p4k_path: dir.join("Data.p4k"),
            build_id: "b".into(),
            version: "4.10.2-live.12881860".into(),
        }
    }

    #[test]
    fn nothing_kept_reads_as_none_without_parsing() {
        let tmp = tempfile::tempdir().unwrap();
        let service = DataService::new(tmp.path().to_path_buf());
        let install = install(tmp.path());
        assert!(service.mining_hud(&install, "DRAK_Golem").is_none());
        assert!(!service.mining_hud_failed(&install, "DRAK_Golem"));
        assert_eq!(service.missing_mining_huds(&install), MINING_HUD_SHIPS);
    }

    #[test]
    fn a_failed_ship_is_remembered_and_not_tried_again() {
        let tmp = tempfile::tempdir().unwrap();
        let service = DataService::new(tmp.path().to_path_buf());
        let install = install(tmp.path());
        let dir = service.build_dir(&install);
        mark_failed(&dir, "GAMA_Hyun", "no hull geometry");
        assert!(service.mining_hud_failed(&install, "GAMA_Hyun"));
        assert!(service.mining_hud(&install, "GAMA_Hyun").is_none());
        let missing = service.missing_mining_huds(&install);
        assert!(!missing.contains(&"GAMA_Hyun"));
        assert_eq!(missing.len(), MINING_HUD_SHIPS.len() - 1);
        // with every ship kept or failed, the fallback has nothing to parse
        // for: it returns without opening the (absent) p4k
        for ship in missing {
            mark_failed(&dir, ship, "test");
        }
        let cook = service.cook_mining_huds(&install).unwrap();
        assert!(cook.cooked.is_empty() && cook.failed.is_empty());
    }

    #[test]
    fn a_failure_of_another_pin_is_tried_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(
            dir.join("mining-hud-screenscan-d7a22a8-GAMA_Hyun.failed"),
            "x",
        )
        .unwrap();
        assert!(!failed(dir, "GAMA_Hyun"));
        assert!(missing(dir).contains(&"GAMA_Hyun"));
    }

    #[test]
    fn a_layout_of_another_stamp_goes_when_a_new_one_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let old = dir.join("mining-hud-screenscan-d7a22a8-DRAK_Golem.json");
        let old_failure = dir.join("mining-hud-screenscan-d7a22a8-DRAK_Golem.failed");
        let other_ship = dir.join("mining-hud-screenscan-d7a22a8-MISC_Prospector.json");
        let unrelated = dir.join("foundations.cook");
        let path = file(dir, "DRAK_Golem");
        for p in [&old, &old_failure, &other_ship, &unrelated, &path] {
            std::fs::write(p, b"{}").unwrap();
        }
        drop_others(dir, "DRAK_Golem", &path);
        assert!(!old.exists() && !old_failure.exists());
        assert!(other_ship.exists() && unrelated.exists() && path.exists());
        // a ship that cooks after it failed loses its mark
        mark_failed(dir, "MISC_Prospector", "x");
        assert!(failed(dir, "MISC_Prospector") && !other_ship.exists());
        let kept = file(dir, "MISC_Prospector");
        std::fs::write(&kept, b"{}").unwrap();
        drop_others(dir, "MISC_Prospector", &kept);
        assert!(!failed(dir, "MISC_Prospector") && kept.exists());
    }

    /// Every mining ship's layout cooked from a real install into
    /// `STARLUME_HUD_TEST_DIR` (a data dir of its own), the cook step timed
    /// on its own over a DataCore already parsed, as the load runs it.
    /// ```text
    /// STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
    /// STARLUME_HUD_TEST_DIR=<scratch> \
    ///   cargo test -p svc-data --lib hud::tests::real -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K and STARLUME_HUD_TEST_DIR"]
    fn real_every_mining_ship_cooks_in_one_parse() {
        let p4k = PathBuf::from(std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K"));
        let root = PathBuf::from(std::env::var("STARLUME_HUD_TEST_DIR").expect("the data dir"));
        let install = InstallRef {
            channel_key: "live".into(),
            p4k_path: p4k,
            build_id: "ships-test".into(),
            version: "ships-test".into(),
        };
        let service = DataService::new(root);
        let t = Instant::now();
        let cooked = service.load(&install, |_| {}).expect("load");
        println!("load: {:.1} s", t.elapsed().as_secs_f32());
        let dir = service.build_dir(&install);

        // the ships the data says carry a mining laser, with their hulls
        type Guids = std::collections::HashSet<sc_holotable::asset::Guid>;
        let lasers: Guids = cooked.mining.lasers.iter().map(|l| l.guid).collect();
        fn carries(mounted: &[crate::ships::Mounted], lasers: &Guids) -> bool {
            mounted.iter().any(|m| {
                m.item.is_some_and(|g| lasers.contains(&g)) || carries(&m.children, lasers)
            })
        }
        for e in &cooked.ships.listed {
            if let Some((_, v)) = cooked.ships.by_record_name(&e.record_name)
                && carries(&v.stock, &lasers)
            {
                println!(
                    "mining vehicle {} {:?} hull {:?} maker {:?}",
                    e.record_name, v.listing, v.geometry, v.manufacturer
                );
            }
        }
        drop(cooked);

        // the step on its own: a DataCore as the load holds it, every ship
        // cooked into a directory of its own
        let assets = AssetSource::open(&install.p4k_path).expect("p4k");
        let t = Instant::now();
        let (_, datacore) = cache::try_load_extract(&dir, &install).expect("the extract snapshot");
        println!(
            "DataCore from the extract snapshot: {:.1} s",
            t.elapsed().as_secs_f32()
        );
        let step = dir.join("step");
        let cook = cook_each(&step, &install, &assets, &datacore, MINING_HUD_SHIPS);
        println!(
            "the step on its own: {:.1} s for {} ships; cooked {:?}",
            cook.elapsed.as_secs_f32(),
            MINING_HUD_SHIPS.len(),
            cook.cooked
        );
        for (ship, e) in &cook.failed {
            println!("failed {ship}: {e}");
        }
        // editions against their base: the same layout but for the name
        let extra: Vec<String> = std::env::var("STARLUME_HUD_TEST_EDITIONS")
            .map(|v| v.split(',').map(str::to_string).collect())
            .unwrap_or_default();
        for pair in &extra {
            let Some((edition, base)) = pair.split_once('=') else {
                continue;
            };
            let t = Instant::now();
            let inst = installation(&install).unwrap();
            let a = cook_layout(&inst, &assets, &datacore, edition);
            let b = cook_layout(&inst, &assets, &datacore, base);
            let same = match (&a, &b) {
                (Ok(a), Ok(b)) => {
                    let (mut a, b) = (a.clone(), b.clone());
                    a.ship = b.ship.clone();
                    serde_json::to_value(&a).unwrap() == serde_json::to_value(&b).unwrap()
                }
                _ => false,
            };
            println!(
                "edition {edition} against {base}: same layout {same} ({:.1} s){}",
                t.elapsed().as_secs_f32(),
                a.err().map(|e| format!("; {e}")).unwrap_or_default()
            );
        }
        drop(datacore);
        assert!(
            missing(&dir).is_empty(),
            "every ship kept or failed after the load"
        );
    }
}
