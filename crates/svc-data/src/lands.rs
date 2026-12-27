//! The ground of the planet or moon one looks at ([`svc_maps::Terrain`]). It
//! is read once and held while one does: from it comes the ground around any
//! point of the body in a part of a second, too quick to be worth a file.

use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use sc_holotable::asset::{AssetSource, Guid};
use sc_holotable::locations::Body;
use svc_maps::{Land, Terrain};

use crate::{DataService, InstallRef};

/// `(build key, body)` and its ground; `None`: it has none.
pub(crate) type Held = ((String, Guid), Option<Arc<Terrain>>);

impl DataService {
    /// A body's ground, read from the game files unless it is the one held.
    /// Blocking for a second or two then.
    pub fn terrain(
        &self,
        install: &InstallRef,
        body: &Body,
    ) -> anyhow::Result<Option<Arc<Terrain>>> {
        let key = (install.build_key(), body.guid);
        let held = || {
            let held = self.terrain.lock().unwrap();
            held.as_ref().filter(|h| h.0 == key).map(|h| h.1.clone())
        };
        if let Some(terrain) = held() {
            return Ok(terrain);
        }
        let _one = self.terrain_read.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(terrain) = held() {
            return Ok(terrain);
        }
        let start = Instant::now();
        // The last one's memory goes before the next one needs as much.
        self.leave_terrain();
        let assets = AssetSource::open(&install.p4k_path)
            .with_context(|| format!("opening {}", install.p4k_path.display()))?;
        let terrain = Terrain::read(&assets, body)?.map(Arc::new);
        tracing::info!(
            body = body.short_id(),
            ground = terrain.is_some(),
            elapsed_ms = start.elapsed().as_millis(),
            "read a body's ground"
        );
        *self.terrain.lock().unwrap() = Some((key, terrain.clone()));
        Ok(terrain)
    }

    /// Nobody looks at that body any more.
    pub fn leave_terrain(&self) {
        *self.terrain.lock().unwrap() = None;
    }

    /// The ground around the point of a body straight above or below `at` (m
    /// from its middle, in its frame); `None` on one without ground.
    pub fn land(
        &self,
        install: &InstallRef,
        body: &Body,
        at: [f64; 3],
    ) -> anyhow::Result<Option<Land>> {
        let terrain = self.terrain(install, body)?;
        terrain.map(|t| t.land(at)).transpose()
    }
}
