//! What the ground of planets and moons is like ([`svc_maps::Relief`]), each
//! in a file of its own beside the build's floor plans
//! (`relief-<body>.cook`), read from the game files the first time a globe
//! asks for it. None is held in memory: the page holds what it draws.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Context;
use sc_holotable::asset::{AssetSource, ProcessedSnapshot};
use sc_holotable::locations::Body;
use svc_maps::{RELIEF_REV, Relief};

use crate::{DataService, InstallRef, cache};

/// Every saved relief's name starts so.
pub(crate) const PREFIX: &str = "relief-";

fn file(dir: &Path, body: &Body) -> PathBuf {
    dir.join(format!("{PREFIX}{}.cook", body.guid))
}

/// The outer `None`: not read yet. The inner one: a body without ground.
fn load(dir: &Path, install: &InstallRef, body: &Body) -> Option<Option<Relief>> {
    let path = Some(file(dir, body)).filter(|p| p.exists())?;
    let snap = ProcessedSnapshot::<Option<Relief>>::load(&path, RELIEF_REV)
        .inspect_err(|e| tracing::info!(body = body.short_id(), "saved relief unusable ({e})"))
        .ok()?;
    cache::same_build(&snap.meta.build_id, install).then(|| snap.into_index())
}

fn save(
    dir: &Path,
    install: &InstallRef,
    body: &Body,
    relief: &Option<Relief>,
) -> anyhow::Result<()> {
    let path = file(dir, body);
    ProcessedSnapshot::new(cache::meta_for(install), RELIEF_REV, relief.clone())
        .save(&path)
        .with_context(|| format!("writing {}", path.display()))
}

impl DataService {
    /// A body's relief from its file. **Never builds**; the outer `None`
    /// says this build has none yet, the inner one that the body has no
    /// ground.
    pub fn relief(&self, install: &InstallRef, body: &Body) -> Option<Option<Relief>> {
        load(&self.build_dir(install), install, body)
    }

    /// The relief, built and saved if this build has none yet. Blocking for
    /// some seconds then; one at a time, with floor plans and outsides.
    pub fn build_relief(
        &self,
        install: &InstallRef,
        body: &Body,
    ) -> anyhow::Result<Option<Relief>> {
        let _one = self.map_build.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(held) = self.relief(install, body) {
            return Ok(held);
        }
        let start = Instant::now();
        let assets = AssetSource::open(&install.p4k_path)
            .with_context(|| format!("opening {}", install.p4k_path.display()))?;
        let built = svc_maps::build_relief(&assets, body)?;
        drop(assets);
        // It is there either way; the next start only builds it again.
        if let Err(e) = save(&self.build_dir(install), install, body, &built) {
            tracing::warn!("{e:#}");
        }
        tracing::info!(
            body = body.short_id(),
            ground = built.is_some(),
            elapsed_ms = start.elapsed().as_millis(),
            "read a body's relief"
        );
        Ok(built)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_relief_comes_back_for_its_own_build() {
        let install = |version: &str| InstallRef {
            channel_key: "live".into(),
            // Nothing there: a test that builds instead of loading fails.
            p4k_path: "missing.p4k".into(),
            build_id: "None".into(),
            version: version.into(),
        };
        let body = |guid: &str| Body {
            guid: guid.parse().unwrap(),
            container: "stanton1.socpak".into(),
            system: None,
            position: [0.0; 3],
            radius: 1000.0,
            rotation_period_h: 0.0,
            axis: [0.0, 0.0, 1.0],
            atmosphere_height: None,
            quantum: None,
        };
        let root = tempfile::tempdir().unwrap();
        let service = DataService::new(root.path().to_path_buf());
        let (old, new) = (install("5.0.0-live.100"), install("5.0.0-live.200"));
        let ground = body("f3f28c8d-9891-44f2-8c4f-502039645dde");
        let gas = body("f3f28c8d-9891-44f2-8c4f-502039645ddf");
        let relief = Relief {
            heights: vec![1, 2],
            ..Relief::default()
        };
        assert!(service.relief(&old, &ground).is_none());
        let dir = service.build_dir(&old);
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &old, &ground, &Some(relief.clone())).unwrap();
        save(&dir, &old, &gas, &None).unwrap();

        assert_eq!(service.relief(&old, &ground), Some(Some(relief.clone())));
        assert_eq!(service.build_relief(&old, &ground).unwrap(), Some(relief));
        assert_eq!(service.build_relief(&old, &gas).unwrap(), None);
        assert!(service.relief(&new, &ground).is_none());
    }
}
