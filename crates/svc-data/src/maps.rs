//! The floor plans of the places in [`svc_maps::SITES`], each in a file of
//! its own beside the build's other snapshots (`map-<id>.cook`), so they go
//! with the build when that is pruned or wiped.
//!
//! **Built on demand, not in the cook.** A map takes seconds of its own and
//! needs nothing of the DataCore, so the first look at a place builds it
//! ([`DataService::build_map`]) and every later one reads the file
//! ([`DataService::map`]). One place at a time: reading one holds a lot of
//! geometry. A map is built again when the game or
//! [`svc_maps::MAP_REV`] changes, never because the cook did.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, anyhow};
use sc_holotable::asset::{AssetSource, ProcessedSnapshot};
use svc_maps::{MAP_REV, MapSite, PlaceMap};

use crate::{DataService, InstallRef, cache};

/// Every saved map's name starts so.
const PREFIX: &str = "map-";

fn file(dir: &Path, site: &MapSite) -> PathBuf {
    dir.join(format!("{PREFIX}{}.cook", site.id))
}

fn save(dir: &Path, install: &InstallRef, site: &MapSite, map: &PlaceMap) -> anyhow::Result<u64> {
    let path = file(dir, site);
    ProcessedSnapshot::new(cache::meta_for(install), MAP_REV, map.clone())
        .save(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0))
}

fn load(dir: &Path, install: &InstallRef, site: &MapSite) -> Option<PlaceMap> {
    let path = file(dir, site);
    if !path.exists() {
        return None;
    }
    let snap = ProcessedSnapshot::<PlaceMap>::load(&path, MAP_REV)
        .inspect_err(|e| tracing::info!(site = site.id, "saved map unusable ({e})"))
        .ok()?;
    cache::same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

/// Delete a build's maps and outsides, slimming it to its extract.
pub(crate) fn drop_all(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ours = [
            PREFIX,
            crate::outsides::PREFIX,
            crate::reliefs::PREFIX,
            crate::outsides::PLACED,
        ]
        .iter()
        .any(|p| name.starts_with(p));
        if ours && name.ends_with(".cook") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn known(id: &str) -> anyhow::Result<&'static MapSite> {
    svc_maps::site(id).ok_or_else(|| anyhow!("no map of {id:?}"))
}

impl DataService {
    /// A place's map for an install's build: from memory, else from its
    /// file. **Never builds**; `None` until [`Self::build_map`] has.
    pub fn map(&self, install: &InstallRef, id: &str) -> Option<Arc<PlaceMap>> {
        let site = svc_maps::site(id)?;
        let key = (install.build_key(), site.id);
        if let Some(map) = self.maps.lock().unwrap().get(&key) {
            return Some(Arc::clone(map));
        }
        let map = Arc::new(load(&self.build_dir(install), install, site)?);
        self.maps.lock().unwrap().insert(key, Arc::clone(&map));
        Some(map)
    }

    /// A place's map, built and saved if this build has none yet. Blocking
    /// for some seconds then: the shell wraps it in `spawn_blocking`. Two
    /// calls never build at once, and the second gets the first one's map.
    pub fn build_map(&self, install: &InstallRef, id: &str) -> anyhow::Result<Arc<PlaceMap>> {
        let site = known(id)?;
        if let Some(map) = self.map(install, id) {
            return Ok(map);
        }
        let _one = self.map_build.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(map) = self.map(install, id) {
            return Ok(map);
        }
        let start = Instant::now();
        let assets = AssetSource::open(&install.p4k_path)
            .with_context(|| format!("opening {}", install.p4k_path.display()))?;
        let map = Arc::new(site.build(&assets)?);
        drop(assets);
        let dir = self.build_dir(install);
        // The map is there either way; the next start only builds it again.
        let bytes = save(&dir, install, site, &map)
            .inspect_err(|e| tracing::warn!("{e:#}"))
            .unwrap_or(0);
        tracing::info!(
            site = site.id,
            floors = map.floors.len(),
            unread = map.unread,
            bytes,
            elapsed_ms = start.elapsed().as_millis(),
            "built a map"
        );
        self.maps
            .lock()
            .unwrap()
            .insert((install.build_key(), site.id), Arc::clone(&map));
        Ok(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(version: &str) -> InstallRef {
        InstallRef {
            channel_key: "live".into(),
            // Nothing there: a test that builds instead of loading fails.
            p4k_path: "missing.p4k".into(),
            build_id: "None".into(),
            version: version.into(),
        }
    }

    #[test]
    fn a_saved_map_serves_its_own_build_only() {
        let root = tempfile::tempdir().unwrap();
        let service = DataService::new(root.path().to_path_buf());
        let (old, new) = (install("5.0.0-live.100"), install("5.0.0-live.200"));
        let site = &svc_maps::SITES[0];
        let map = PlaceMap {
            floors: vec![],
            unread: 3,
        };
        assert!(service.map(&old, site.id).is_none());
        let dir = service.build_dir(&old);
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &old, site, &map).unwrap();

        assert_eq!(service.map(&old, site.id).as_deref(), Some(&map));
        assert_eq!(*service.build_map(&old, site.id).unwrap(), map);
        // The same file under the next build is stale.
        let next = service.build_dir(&new);
        std::fs::create_dir_all(&next).unwrap();
        std::fs::copy(file(&dir, site), file(&next, site)).unwrap();
        assert!(service.map(&new, site.id).is_none());
        assert!(service.build_map(&new, site.id).is_err());

        service.evict();
        assert!(service.map(&old, site.id).is_some(), "back from its file");
        service.wipe(Some(&old)).unwrap();
        assert!(service.map(&old, site.id).is_none());
    }

    #[test]
    fn slimming_a_build_drops_its_maps_alone() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "map-checkmate.cook",
            "outside-x.cook",
            "loot.cook",
            "extract.snap",
        ] {
            std::fs::write(dir.path().join(name), "x").unwrap();
        }
        drop_all(dir.path());
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["extract.snap", "loot.cook"]);
    }

    #[test]
    fn an_unknown_place_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let service = DataService::new(root.path().to_path_buf());
        assert!(
            service
                .build_map(&install("5.0.0-live.100"), "nowhere")
                .is_err()
        );
    }
}
