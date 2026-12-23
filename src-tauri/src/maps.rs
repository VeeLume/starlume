//! The Map page: the places with floor plans, and one place's plans.
//! App framework (CONTRIBUTING module rule 4): `svc-data` builds and keeps
//! them from the player's own install, so no command touches the network.

use svc_maps::PlaceMap;
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::activity::{Activity, ActivityKind};
use crate::data::install_for;
use crate::error::AppError;

/// A place that has a map.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MapSiteView {
    pub id: String,
    pub name: String,
    /// Which part, where a place has several maps.
    pub part: Option<String>,
    /// Maps with the same one stand together.
    pub group: String,
    pub system: String,
    /// Where in the system, or which places share this layout.
    pub near: String,
}

/// Every place with a map, those of one group together.
#[tauri::command]
#[specta::specta]
pub(crate) fn map_sites() -> Vec<MapSiteView> {
    svc_maps::SITES
        .iter()
        .map(|s| MapSiteView {
            id: s.id.into(),
            name: s.name.into(),
            part: s.part.map(Into::into),
            group: s.group.into(),
            system: s.system.into(),
            near: s.near.into(),
        })
        .collect()
}

/// One place's floors. The first look at a place in a build reads the game
/// files for some seconds, shown as an activity; later ones read the file
/// it left.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_place(
    app: AppHandle,
    channel: String,
    id: String,
) -> Result<PlaceMap, AppError> {
    let install = install_for(&app, &channel).await?;
    let data = app.state::<AppState>().data.clone();
    let map = tauri::async_runtime::spawn_blocking(move || {
        if let Some(map) = data.map(&install, &id) {
            return Ok(map);
        }
        let name = svc_maps::site(&id).map_or(id.as_str(), |s| s.name);
        let _activity = Activity::start(
            &app,
            ActivityKind::Map,
            Some(&install.channel_key),
            format!("Drawing the map of {name}"),
        );
        data.build_map(&install, &id)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(PlaceMap::clone(&map))
}
