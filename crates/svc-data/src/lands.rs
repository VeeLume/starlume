//! The ground around the places that stand on one ([`svc_maps::Land`]), each
//! in a file of its own beside the build's floor plans (`land-<entry>.cook`),
//! read from the game files the first time one zooms in on the place. None is
//! held in memory: the page holds what it draws.

use std::path::{Path, PathBuf};

use anyhow::Context;
use sc_holotable::asset::{Guid, ProcessedSnapshot};
use sc_holotable::locations::Bodies;
use svc_maps::{LAND_REV, Land};

use crate::{DataService, InstallRef, cache};

/// Every saved land's name starts so.
pub(crate) const PREFIX: &str = "land-";

/// `entry` names a file: only a GUID does.
fn file(dir: &Path, entry: &str) -> Option<PathBuf> {
    entry.parse::<Guid>().ok()?;
    Some(dir.join(format!("{PREFIX}{}.cook", entry.to_ascii_lowercase())))
}

/// The outer `None`: not read yet. The inner one: it stands on no ground.
fn load(dir: &Path, install: &InstallRef, entry: &str) -> Option<Option<Land>> {
    let path = file(dir, entry).filter(|p| p.exists())?;
    let snap = ProcessedSnapshot::<Option<Land>>::load(&path, LAND_REV)
        .inspect_err(|e| tracing::info!(entry, "saved land unusable ({e})"))
        .ok()?;
    cache::same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

pub(crate) fn save(
    dir: &Path,
    install: &InstallRef,
    entry: &str,
    land: &Option<Land>,
) -> anyhow::Result<()> {
    let path = file(dir, entry).with_context(|| format!("{entry} is no GUID"))?;
    ProcessedSnapshot::new(cache::meta_for(install), LAND_REV, land.clone())
        .save(&path)
        .with_context(|| format!("writing {}", path.display()))
}

impl DataService {
    /// The ground around a star map entry from its file. **Never builds**;
    /// the outer `None` says this build has none yet, the inner one that the
    /// place stands on no ground.
    pub fn land(&self, install: &InstallRef, entry: &str) -> Option<Option<Land>> {
        load(&self.build_dir(install), install, entry)
    }

    /// The ground around it, built and saved with its outside if this build
    /// has none yet ([`build_outside`](DataService::build_outside), which says
    /// what `maps` and `bodies` are). Blocking for some seconds then.
    pub fn build_land(
        &self,
        install: &InstallRef,
        entry: &str,
        maps: &[String],
        bodies: &Bodies,
    ) -> anyhow::Result<Option<Land>> {
        let _one = self.map_build.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = self.land(install, entry) {
            return Ok(held);
        }
        Ok(self.build_place(install, entry, maps, bodies)?.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_land_comes_back_for_its_own_build() {
        let install = |version: &str| InstallRef {
            channel_key: "live".into(),
            // Nothing there: a test that builds instead of loading fails.
            p4k_path: "missing.p4k".into(),
            build_id: "None".into(),
            version: version.into(),
        };
        let root = tempfile::tempdir().unwrap();
        let service = DataService::new(root.path().to_path_buf());
        let (old, new) = (install("5.0.0-live.100"), install("5.0.0-live.200"));
        let ground = "f3f28c8d-9891-44f2-8c4f-502039645dde";
        let space = "f3f28c8d-9891-44f2-8c4f-502039645ddf";
        let land = Land {
            heights: vec![1, 2],
            ..Land::default()
        };
        assert!(service.land(&old, ground).is_none());
        let dir = service.build_dir(&old);
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &old, ground, &Some(land.clone())).unwrap();
        save(&dir, &old, space, &None).unwrap();
        assert!(save(&dir, &old, "../x", &None).is_err());

        assert_eq!(service.land(&old, ground), Some(Some(land.clone())));
        let bodies = Bodies::default();
        assert_eq!(
            service.build_land(&old, ground, &[], &bodies).unwrap(),
            Some(land)
        );
        assert_eq!(service.build_land(&old, space, &[], &bodies).unwrap(), None);
        assert!(service.land(&new, ground).is_none());
    }
}
