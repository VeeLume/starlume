//! Places from outside ([`svc_maps::Outside`]), each in a file of its own
//! beside the build's floor plans (`outside-<entry>.cook`) and, like those,
//! read from the game files the first time one asks for it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use sc_holotable::asset::{AssetSource, Guid, ProcessedSnapshot};
use sc_holotable::locations::Bodies;
use svc_maps::{Land, OUTSIDE_REV, Outside};

use crate::{DataService, InstallRef, cache, lands};

/// Every saved outside's name starts so.
pub(crate) const PREFIX: &str = "outside-";

/// `(build key, star map entry)` and its outside.
pub(crate) type Held = ((String, String), Arc<Outside>);

/// `entry` names a file: only a GUID does.
fn file(dir: &Path, entry: &str) -> Option<PathBuf> {
    entry.parse::<Guid>().ok()?;
    Some(dir.join(format!("{PREFIX}{}.cook", entry.to_ascii_lowercase())))
}

fn load(dir: &Path, install: &InstallRef, entry: &str) -> Option<Outside> {
    let path = file(dir, entry).filter(|p| p.exists())?;
    let snap = ProcessedSnapshot::<Outside>::load(&path, OUTSIDE_REV)
        .inspect_err(|e| tracing::info!(entry, "saved outside unusable ({e})"))
        .ok()?;
    cache::same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

fn save(dir: &Path, install: &InstallRef, entry: &str, outside: &Outside) -> anyhow::Result<u64> {
    let path = file(dir, entry).with_context(|| format!("{entry} is no GUID"))?;
    ProcessedSnapshot::new(cache::meta_for(install), OUTSIDE_REV, outside.clone())
        .save(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0))
}

impl DataService {
    /// A star map entry's outside for an install's build: the last one is in
    /// memory, the others in their files. **Never builds**.
    pub fn outside(&self, install: &InstallRef, entry: &str) -> Option<Arc<Outside>> {
        let key = (install.build_key(), entry.to_owned());
        if let Some((k, held)) = &*self.outside.lock().unwrap()
            && *k == key
        {
            return Some(Arc::clone(held));
        }
        let read = Arc::new(load(&self.build_dir(install), install, entry)?);
        *self.outside.lock().unwrap() = Some((key, Arc::clone(&read)));
        Some(read)
    }

    /// The outside, built and saved if this build has none yet. `maps` are
    /// the place's floor plans, `bodies` what it may stand on
    /// ([`CookedData`](crate::CookedData)'s travel data). Blocking for some seconds then; one place at
    /// a time, floor plans included.
    pub fn build_outside(
        &self,
        install: &InstallRef,
        entry: &str,
        maps: &[String],
        bodies: &Bodies,
    ) -> anyhow::Result<Arc<Outside>> {
        if let Some(held) = self.outside(install, entry) {
            return Ok(held);
        }
        let _one = self.map_build.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = self.outside(install, entry) {
            return Ok(held);
        }
        Ok(self.build_place(install, entry, maps, bodies)?.0)
    }

    /// Both what stands there and the ground around it, which are one read of
    /// the game files, each saved in its file. The caller holds `map_build`.
    pub(crate) fn build_place(
        &self,
        install: &InstallRef,
        entry: &str,
        maps: &[String],
        bodies: &Bodies,
    ) -> anyhow::Result<(Arc<Outside>, Option<Land>)> {
        let start = Instant::now();
        let assets = AssetSource::open(&install.p4k_path)
            .with_context(|| format!("opening {}", install.p4k_path.display()))?;
        let (built, land) = svc_maps::build_outside(&assets, entry, maps, bodies)?;
        let built = Arc::new(built);
        drop(assets);
        // They are there either way; the next start only builds them again.
        if let Err(e) = lands::save(&self.build_dir(install), install, entry, &land) {
            tracing::warn!("{e:#}");
        }
        let bytes = save(&self.build_dir(install), install, entry, &built)
            .inspect_err(|e| tracing::warn!("{e:#}"))
            .unwrap_or(0);
        tracing::info!(
            entry,
            shapes = built.shapes.len(),
            spots = built.spots.len(),
            ground = land.is_some(),
            bytes,
            elapsed_ms = start.elapsed().as_millis(),
            "read a place from outside"
        );
        let key = (install.build_key(), entry.to_owned());
        *self.outside.lock().unwrap() = Some((key, Arc::clone(&built)));
        Ok((built, land))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "f3f28c8d-9891-44f2-8c4f-502039645dde";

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
    fn a_saved_outside_comes_back_for_its_own_build() {
        let root = tempfile::tempdir().unwrap();
        let service = DataService::new(root.path().to_path_buf());
        let (old, new) = (install("5.0.0-live.100"), install("5.0.0-live.200"));
        let outside = Outside {
            data: vec![0, 7, 255],
            radius: 50.0,
            ..Outside::default()
        };
        assert!(service.outside(&old, ENTRY).is_none());
        let dir = service.build_dir(&old);
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &old, ENTRY, &outside).unwrap();

        assert_eq!(service.outside(&old, ENTRY).as_deref(), Some(&outside));
        assert_eq!(
            *service
                .build_outside(&old, ENTRY, &[], &Bodies::default())
                .unwrap(),
            outside
        );
        assert!(service.outside(&new, ENTRY).is_none());
        service.evict();
        assert!(service.outside(&old, ENTRY).is_some(), "back from its file");
        service.wipe(Some(&old)).unwrap();
        assert!(service.outside(&old, ENTRY).is_none());
    }

    #[test]
    fn only_a_guid_names_a_file() {
        assert!(file(Path::new("x"), ENTRY).is_some());
        assert!(file(Path::new("x"), "../../settings").is_none());
    }
}
