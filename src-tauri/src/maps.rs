//! The Map page: the star map, the places with floor plans, and one place's
//! plans.
//! App framework (CONTRIBUTING module rule 4): `svc-data` builds and keeps
//! them from the player's own install, so no command touches the network.

use svc_maps::{PlaceMap, StarMap};
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::activity::{Activity, ActivityKind};
use crate::data::{cooked_for, install_for};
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

/// Every body and place of every system.
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_map(app: AppHandle, channel: String) -> Result<StarMap, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    tauri::async_runtime::spawn_blocking(move || cooked.star_map().map)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// The places on the star map that `keys` (star map GUIDs: a storage's
/// place, a trip's stop) are or lie in, in their order. What a layer has at a
/// place comes with the game's own key for it, which can be a room of a
/// station or a point beside it.
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_places(
    app: AppHandle,
    channel: String,
    keys: Vec<String>,
) -> Result<Vec<Option<String>>, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let map = cooked.star_map();
        keys.iter().map(|k| cooked.star_place(&map, k)).collect()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// Where the player was last, by the Session Log; `None` while that module
/// is off, or when no session of late has a place the map knows.
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_here(app: AppHandle, channel: String) -> Result<Option<String>, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    let Some(last) = crate::plans::last_place(&app).await else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let map = cooked.star_map();
        match cooked.place_names().guid(&last) {
            Some(guid) => cooked.star_place(&map, &guid.to_string()),
            None => map.logged(&last).map(str::to_owned),
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}
