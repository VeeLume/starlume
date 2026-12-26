//! The layered snapshot cache (the Hearth `sc_loader::cache` port, slimmed
//! by sc-holotable v0.15 APIs — `AssetConfig::standard()` parses the locale
//! and `ExtractSnapshot::hydrate` replaces the manual re-parse).
//!
//! Two tiers per build directory (`cache/builds/<key>/`, see
//! [`crate::builds`]), both stamped with the build key so a snapshot can
//! never be served for a different build:
//!
//! 1. **Processed snapshot** (`foundations.cook`) — the cooked
//!    [`CookedData`] serialized whole. Sub-second; no parsing. Also
//!    invalidated by a [`DATA_COOK_VERSION`] bump.
//! 2. **Raw extract snapshot** (`extract.snap`) — captured DCB +
//!    `global.ini` bytes; skips p4k reads but still pays the DCB parse.
//!    Also the designated future "fleet reference upload" artifact.
//!
//! Snapshot failures (missing file, version mismatch, staleness, decode
//! error) are non-fatal: they log at info level and the orchestrator in
//! [`crate::DataService::load`] falls through to the next tier. Writes are
//! atomic (`.tmp` + rename) inside sc-holotable.

use std::path::{Path, PathBuf};

use sc_holotable::asset::{
    AssetConfig, AssetData, AssetIndex, AssetSource, Datacore, ExtractSnapshot, ProcessedSnapshot,
    SnapshotCaptureConfig, SnapshotMeta,
};

use crate::blueprints::BlueprintIndex;
use crate::cooked::{CookedData, DATA_COOK_VERSION};
use crate::loot::LootIndex;
use crate::mission_ships::MissionShips;
use crate::ships::ShipVisuals;
use crate::{InstallRef, LoadTier};

pub(crate) const PROCESSED_SNAPSHOT_NAME: &str = "foundations.cook";
/// The ship holo's recipes, written and invalidated with the cook, loaded
/// only when a holo opens.
pub(crate) const VISUALS_SNAPSHOT_NAME: &str = "visuals.cook";
pub(crate) const BLUEPRINTS_SNAPSHOT_NAME: &str = "blueprints.cook";
pub(crate) const LOOT_SNAPSHOT_NAME: &str = "loot.cook";
pub(crate) const MISSION_SHIPS_SNAPSHOT_NAME: &str = "mission-ships.cook";
pub(crate) const EXTRACT_SNAPSHOT_NAME: &str = "extract.snap";
/// Where the files Starlume reads outside a cook sit in the p4k, so reading
/// one never loads the archive's whole file list (see [`save_asset_index`]).
pub(crate) const ASSET_INDEX_NAME: &str = "assets.index";

/// Snapshot provenance from an install's identity fields.
pub(crate) fn meta_for(install: &InstallRef) -> SnapshotMeta {
    SnapshotMeta {
        schema_version: ExtractSnapshot::SCHEMA_VERSION,
        game_version: install.version.clone(),
        build_id: install.build_key(),
        extracted_at: chrono::Utc::now().to_rfc3339(),
    }
}

/// Which cache tier the next load will *likely* use. Cheap — reads only the
/// tiny key sidecars written beside each snapshot, never the snapshot. A
/// snapshot whose key doesn't match this install's build (an SC patch) or
/// the current [`DATA_COOK_VERSION`] (a cook-rev bump) predicts the slower
/// tier the load will actually fall through to, so the UI never promises
/// "~1s" for a rebuild. Not a guarantee: a corrupt snapshot still falls
/// through at load time.
pub(crate) fn predict_tier(dir: &Path, install: &InstallRef) -> LoadTier {
    if dir.join(PROCESSED_SNAPSHOT_NAME).exists()
        && read_key(dir, PROCESSED_SNAPSHOT_NAME).as_deref() == Some(&processed_key(install))
    {
        LoadTier::Processed
    } else if dir.join(EXTRACT_SNAPSHOT_NAME).exists()
        && read_key(dir, EXTRACT_SNAPSHOT_NAME).as_deref() == Some(&extract_key(install))
    {
        LoadTier::Extract
    } else {
        LoadTier::Live
    }
}

/// What a processed snapshot must have been written for to be current.
fn processed_key(install: &InstallRef) -> String {
    format!("{DATA_COOK_VERSION}\n{}", install.build_key())
}

/// What an extract snapshot must have been written for to be current.
fn extract_key(install: &InstallRef) -> String {
    format!(
        "{}\n{}",
        ExtractSnapshot::SCHEMA_VERSION,
        install.build_key()
    )
}

fn key_path(dir: &Path, snapshot: &str) -> PathBuf {
    dir.join(format!("{snapshot}.key"))
}

fn read_key(dir: &Path, snapshot: &str) -> Option<String> {
    std::fs::read_to_string(key_path(dir, snapshot)).ok()
}

/// Record which build/version a snapshot is current for. Written after each
/// save and after each successful load (snapshots predating the sidecar get
/// one on their first use). Best-effort: a missing key only makes the
/// prediction pessimistic.
fn write_key(dir: &Path, snapshot: &str, key: &str) {
    if read_key(dir, snapshot).as_deref() == Some(key) {
        return;
    }
    if let Err(e) = std::fs::write(key_path(dir, snapshot), key) {
        tracing::debug!("failed to write {snapshot} key: {e}");
    }
}

/// Was a snapshot stamped `stamp` written for this install's build? New
/// snapshots carry the build key. Ones from the per-channel era carry the
/// install's staleness key: the version label (whose changelist is the same
/// key) where `build_manifest.id` was `"None"`, or the real manifest id
/// where CIG ships one — that one only ever matches its own install.
pub(crate) fn same_build(stamp: &str, install: &InstallRef) -> bool {
    crate::builds::key_of(stamp) == install.build_key() || stamp == install.build_id
}

/// Try to load the cooked data directly. `None` on any failure — the caller
/// falls through to the next tier. The build_id check catches SC patches
/// since the snapshot was written.
pub(crate) fn try_load_processed(dir: &Path, install: &InstallRef) -> Option<CookedData> {
    let path = dir.join(PROCESSED_SNAPSHOT_NAME);
    if !path.exists() {
        return None;
    }
    let snap = match ProcessedSnapshot::<CookedData>::load(&path, DATA_COOK_VERSION) {
        Ok(s) => s,
        Err(e) => {
            tracing::info!("processed snapshot unusable ({e}); falling back");
            return None;
        }
    };
    if !same_build(&snap.meta.build_id, install) {
        tracing::info!(
            snapshot_build_id = %snap.meta.build_id,
            install_build = %install.build_key(),
            "processed snapshot stale (SC patched); falling back"
        );
        return None;
    }
    write_key(dir, PROCESSED_SNAPSHOT_NAME, &processed_key(install));
    Some(snap.into_index())
}

/// The provenance stamped into a directory's extract snapshot, if it has a
/// readable one. A full read — for one-time adoption of legacy dirs only.
pub(crate) fn extract_meta(dir: &Path) -> Option<SnapshotMeta> {
    ExtractSnapshot::load(&dir.join(EXTRACT_SNAPSHOT_NAME))
        .ok()
        .map(|snap| snap.meta)
}

/// Delete the cooked snapshots (and the key) — slimming an archived build
/// to its extract.
pub(crate) fn drop_processed(dir: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_file(key_path(dir, PROCESSED_SNAPSHOT_NAME));
    let _ = std::fs::remove_file(dir.join(VISUALS_SNAPSHOT_NAME));
    let _ = std::fs::remove_file(dir.join(BLUEPRINTS_SNAPSHOT_NAME));
    let _ = std::fs::remove_file(dir.join(LOOT_SNAPSHOT_NAME));
    let _ = std::fs::remove_file(dir.join(MISSION_SHIPS_SNAPSHOT_NAME));
    let _ = std::fs::remove_file(dir.join(ASSET_INDEX_NAME));
    crate::maps::drop_all(dir);
    std::fs::remove_file(dir.join(PROCESSED_SNAPSHOT_NAME))
}

/// List every file a holo or a box picture can need and every known single file, while the
/// cook has the archive open anyway. Failure is non-fatal (logged): without
/// an index, reads open the whole archive as they would otherwise.
pub(crate) fn save_asset_index(
    dir: &Path,
    assets: &AssetSource,
    visuals: &ShipVisuals,
    loot: &LootIndex,
) {
    let path = dir.join(ASSET_INDEX_NAME);
    let mut index = match AssetIndex::builder(assets) {
        Ok(index) => index,
        Err(e) => {
            tracing::warn!("can't build the asset index: {e}");
            return;
        }
    };
    visuals.visuals.add_files(&mut index);
    crate::loot::add_files(loot, assets, &mut index);
    for file in crate::KNOWN_P4K_FILES {
        index.add(file);
    }
    // Every language's stock text: `user.cfg` picks one at read time.
    let languages: Vec<String> = assets
        .find(|name| {
            let name = name.to_ascii_lowercase().replace('/', "\\");
            name.contains("\\localization\\") && name.ends_with("\\global.ini")
        })
        .map(|entry| entry.name.to_string())
        .collect();
    for language in &languages {
        index.add(language);
    }
    let bytes = index.finish().to_bytes();
    match app_kit::atomic_write(&path, &bytes) {
        Ok(()) => tracing::info!(bytes = bytes.len(), "wrote the asset index"),
        Err(e) => tracing::warn!("failed to save {}: {e}", path.display()),
    }
}

/// Load the ship holo's recipes. `None` on any failure: the holo falls back
/// to the picture and the next cook writes them again.
pub(crate) fn try_load_visuals(dir: &Path, install: &InstallRef) -> Option<ShipVisuals> {
    let path = dir.join(VISUALS_SNAPSHOT_NAME);
    let snap = ProcessedSnapshot::<ShipVisuals>::load(&path, DATA_COOK_VERSION)
        .inspect_err(|e| tracing::info!("ship visuals snapshot unusable ({e})"))
        .ok()?;
    same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

/// The blueprint catalog from its snapshot; `None` until a cook has written
/// it for this build.
pub(crate) fn try_load_blueprints(dir: &Path, install: &InstallRef) -> Option<BlueprintIndex> {
    let path = dir.join(BLUEPRINTS_SNAPSHOT_NAME);
    let snap = ProcessedSnapshot::<BlueprintIndex>::load(&path, DATA_COOK_VERSION)
        .inspect_err(|e| tracing::info!("blueprint snapshot unusable ({e})"))
        .ok()?;
    same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

/// Persist the blueprint catalog. Failure is non-fatal (logged).
pub(crate) fn save_blueprints(dir: &Path, install: &InstallRef, blueprints: BlueprintIndex) {
    let path = dir.join(BLUEPRINTS_SNAPSHOT_NAME);
    let saved =
        ProcessedSnapshot::new(meta_for(install), DATA_COOK_VERSION, blueprints).save(&path);
    match saved {
        Ok(()) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            tracing::info!(bytes = size, "wrote blueprint snapshot");
        }
        Err(e) => tracing::warn!("failed to save blueprints to {}: {e}", path.display()),
    }
}

pub(crate) fn try_load_loot(dir: &Path, install: &InstallRef) -> Option<LootIndex> {
    let path = dir.join(LOOT_SNAPSHOT_NAME);
    let snap = ProcessedSnapshot::<LootIndex>::load(&path, DATA_COOK_VERSION)
        .inspect_err(|e| tracing::info!("loot snapshot unusable ({e})"))
        .ok()?;
    same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

/// Persist the loot index. Failure is non-fatal (logged).
pub(crate) fn save_loot(dir: &Path, install: &InstallRef, loot: LootIndex) {
    let path = dir.join(LOOT_SNAPSHOT_NAME);
    let saved = ProcessedSnapshot::new(meta_for(install), DATA_COOK_VERSION, loot).save(&path);
    match saved {
        Ok(()) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            tracing::info!(bytes = size, "wrote loot snapshot");
        }
        Err(e) => tracing::warn!("failed to save loot to {}: {e}", path.display()),
    }
}

pub(crate) fn try_load_mission_ships(dir: &Path, install: &InstallRef) -> Option<MissionShips> {
    let path = dir.join(MISSION_SHIPS_SNAPSHOT_NAME);
    let snap = ProcessedSnapshot::<MissionShips>::load(&path, DATA_COOK_VERSION)
        .inspect_err(|e| tracing::info!("mission ship snapshot unusable ({e})"))
        .ok()?;
    same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

/// Persist the ships missions spawn. Failure is non-fatal (logged).
pub(crate) fn save_mission_ships(dir: &Path, install: &InstallRef, ships: MissionShips) {
    let path = dir.join(MISSION_SHIPS_SNAPSHOT_NAME);
    let saved = ProcessedSnapshot::new(meta_for(install), DATA_COOK_VERSION, ships).save(&path);
    match saved {
        Ok(()) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            tracing::info!(bytes = size, "wrote mission ship snapshot");
        }
        Err(e) => tracing::warn!("failed to save mission ships to {}: {e}", path.display()),
    }
}

/// Persist the ship holo's recipes. Failure is non-fatal (logged).
pub(crate) fn save_visuals(dir: &Path, install: &InstallRef, visuals: ShipVisuals) {
    let path = dir.join(VISUALS_SNAPSHOT_NAME);
    let saved = ProcessedSnapshot::new(meta_for(install), DATA_COOK_VERSION, visuals).save(&path);
    match saved {
        Ok(()) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            tracing::info!(bytes = size, "wrote ship visuals snapshot");
        }
        Err(e) => tracing::warn!("failed to save ship visuals to {}: {e}", path.display()),
    }
}

/// Persist the cooked data. Failure is non-fatal (logged): the load already
/// succeeded, the next session just re-cooks.
pub(crate) fn save_processed(dir: &Path, install: &InstallRef, cooked: &CookedData) {
    let path = dir.join(PROCESSED_SNAPSHOT_NAME);
    if let Err(e) = cooked.save(meta_for(install), &path) {
        tracing::warn!(
            "failed to save processed snapshot to {}: {e}",
            path.display()
        );
    } else {
        write_key(dir, PROCESSED_SNAPSHOT_NAME, &processed_key(install));
        tracing::debug!("wrote processed snapshot to {}", path.display());
    }
}

/// Try to hydrate the raw extract snapshot into a live `Datacore` +
/// `AssetData` (locale included via `AssetConfig::standard()`). `None` on
/// any failure. Skips p4k reads entirely; still pays the DCB-parse cost.
pub(crate) fn try_load_extract(dir: &Path, install: &InstallRef) -> Option<(AssetData, Datacore)> {
    let path = dir.join(EXTRACT_SNAPSHOT_NAME);
    if !path.exists() {
        return None;
    }
    let snap = match ExtractSnapshot::load(&path) {
        Ok(s) => s,
        Err(e) => {
            tracing::info!("extract snapshot unusable ({e}); falling back to live parse");
            return None;
        }
    };
    if !same_build(&snap.meta.build_id, install) {
        tracing::info!(
            snapshot_build_id = %snap.meta.build_id,
            install_build = %install.build_key(),
            "extract snapshot stale (SC patched); falling back to live parse"
        );
        return None;
    }
    match snap.hydrate(&AssetConfig::standard()) {
        Ok(pair) => {
            write_key(dir, EXTRACT_SNAPSHOT_NAME, &extract_key(install));
            Some(pair)
        }
        Err(e) => {
            tracing::info!("extract snapshot hydrate failed ({e}); falling back to live parse");
            None
        }
    }
}

/// Capture + persist the raw extract snapshot while the p4k source is still
/// open. Failure is non-fatal (logged).
pub(crate) fn save_extract(dir: &Path, install: &InstallRef, assets: &AssetSource) {
    let path = dir.join(EXTRACT_SNAPSHOT_NAME);
    let snap = match ExtractSnapshot::capture(
        assets,
        meta_for(install),
        &SnapshotCaptureConfig::standard(),
    ) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("failed to capture extract snapshot: {e}");
            return;
        }
    };
    if let Err(e) = snap.save(&path) {
        tracing::warn!("failed to save extract snapshot to {}: {e}", path.display());
    } else {
        write_key(dir, EXTRACT_SNAPSHOT_NAME, &extract_key(install));
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        tracing::info!(bytes = size, "wrote extract snapshot to {}", path.display());
    }
}
