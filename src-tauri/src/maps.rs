//! The Map page: the star map, the places with floor plans, and one place's
//! plans.
//! App framework (CONTRIBUTING module rule 4): `svc-data` builds and keeps
//! them from the player's own install, and what there is at a place comes
//! from UEX's lists on disk, so no command touches the network.

use std::sync::Arc;

use svc_maps::{Outside, OutsideShape, OutsideSpot, PlaceMap, Stands, StarMap};
use svc_uex::Service;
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

/// A place from outside. The shapes themselves are bytes
/// ([`map_outside_data`]); this says what lies where in them.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OutsideView {
    pub shapes: Vec<OutsideShape>,
    pub spots: Vec<OutsideSpot>,
    pub middle: [f32; 3],
    pub radius: f32,
    /// Where on a planet or moon, if it stands on the ground of one.
    pub stands: Option<Stands>,
    /// Where the ground around it is open ([`Outside::holes`]).
    pub holes: Vec<[[f32; 4]; 3]>,
}

/// What a star map entry (`place`) looks like from outside. The first look at
/// one in a build reads the game files for some seconds, shown as an
/// activity.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_outside(
    app: AppHandle,
    channel: String,
    place: String,
) -> Result<OutsideView, AppError> {
    let outside = outside_of(app, channel, place).await?;
    Ok(OutsideView {
        shapes: outside.shapes.clone(),
        spots: outside.spots.clone(),
        middle: outside.middle,
        radius: outside.radius,
        stands: outside.stands.clone(),
        holes: outside.holes.clone(),
    })
}

/// Bytes the page gets as an `ArrayBuffer`, not as the numbers its
/// TypeScript type says: ten megabytes of JSON take seconds.
#[derive(specta::Type)]
pub struct RawBytes(Vec<u8>);
impl tauri::ipc::IpcResponse for RawBytes {
    fn body(self) -> tauri::Result<tauri::ipc::InvokeResponseBody> {
        Ok(tauri::ipc::InvokeResponseBody::Raw(self.0))
    }
}

/// The shapes of [`map_outside`] ([`Outside::data`]).
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_outside_data(
    app: AppHandle,
    channel: String,
    place: String,
) -> Result<RawBytes, AppError> {
    let outside = outside_of(app, channel, place).await?;
    Ok(RawBytes(outside.data.clone()))
}

async fn outside_of(
    app: AppHandle,
    channel: String,
    place: String,
) -> Result<Arc<Outside>, AppError> {
    let install = install_for(&app, &channel).await?;
    let data = app.state::<AppState>().data.clone();
    let cooked = cooked_for(&app, &channel).await?;
    let outside = tauri::async_runtime::spawn_blocking(move || {
        if let Some(held) = data.outside(&install, &place) {
            return Ok(held);
        }
        let map = cooked.star_map().map;
        let places = || map.systems.iter().flat_map(|s| &s.places);
        let entry = places().find(|p| p.id == place);
        let name = entry.map_or(&place, |p| &p.name);
        let maps = entry.map_or(&[][..], |p| &p.maps);
        let all: Vec<String> = (places().filter(|p| p.outside))
            .map(|p| p.id.clone())
            .collect();
        let _activity = Activity::start(
            &app,
            ActivityKind::Map,
            Some(&install.channel_key),
            format!("Reading {name}"),
        );
        data.build_outside(&install, &place, maps, &all, cooked.ships.travel.bodies())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(outside)
}

/// How high the ground of a planet or moon is all around it
/// ([`Relief::packed`](svc_maps::Relief::packed)); no bytes for one without
/// ground. `body` is its star map entry. The first look at one in a build
/// reads the game files for some seconds, shown as an activity.
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_relief(
    app: AppHandle,
    channel: String,
    body: String,
) -> Result<RawBytes, AppError> {
    let install = install_for(&app, &channel).await?;
    let data = app.state::<AppState>().data.clone();
    let cooked = cooked_for(&app, &channel).await?;
    let relief = tauri::async_runtime::spawn_blocking(move || {
        let Some(of) = cooked.star_body(&body) else {
            return Ok(None);
        };
        if let Some(held) = data.relief(&install, of) {
            return Ok(held);
        }
        let map = cooked.star_map().map;
        let name = (map.systems.into_iter())
            .flat_map(|s| s.bodies)
            .find(|b| b.id == body)
            .map_or(body, |b| b.name);
        let _activity = Activity::start(
            &app,
            ActivityKind::Map,
            Some(&install.channel_key),
            format!("Reading the ground of {name}"),
        );
        data.build_relief(&install, of)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(RawBytes(relief.map_or_else(Vec::new, |r| r.packed())))
}

/// The ground around the point of a body straight above or below `at` (m from
/// its middle, in its frame), as [`Land::packed`](svc_maps::Land::packed); no
/// bytes for a body without ground. `body` is its star map entry. A second or
/// two for the first point of a body, a part of one for the next: its ground
/// is held until [`map_leave`].
#[tauri::command]
#[specta::specta]
pub(crate) async fn map_land(
    app: AppHandle,
    channel: String,
    body: String,
    at: [f64; 3],
) -> Result<RawBytes, AppError> {
    let install = install_for(&app, &channel).await?;
    let data = app.state::<AppState>().data.clone();
    let cooked = cooked_for(&app, &channel).await?;
    let land = tauri::async_runtime::spawn_blocking(move || {
        (cooked.star_body(&body))
            .map(|of| data.land(&install, of, at))
            .transpose()
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(RawBytes(
        land.flatten().map_or_else(Vec::new, |l| l.packed()),
    ))
}

/// The map is closed: the ground it held is let go of.
#[tauri::command]
#[specta::specta]
pub(crate) fn map_leave(app: AppHandle) {
    app.state::<AppState>().data.leave_terrain();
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

/// What one can get done at a place, by UEX.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StarServicesView {
    /// The place on the star map.
    pub place: String,
    /// Its landing pads, small to large.
    pub pads: Vec<String>,
    pub services: Vec<Service>,
    pub shops: Vec<StarShopView>,
}
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StarShopView {
    pub name: String,
    pub sells: Vec<Service>,
}

/// What there is at each place of the star map, from the lists UEX left on
/// disk; empty before the first refresh ([`crate::uex::uex_refresh`]).
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_services(
    app: AppHandle,
    channel: String,
) -> Result<Vec<StarServicesView>, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    let uex = app.state::<AppState>().uex.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let places = uex.places();
        let map = cooked.star_map();
        let mut out: Vec<StarServicesView> = Vec::new();
        for p in places {
            let Some(id) = map.named(&p.system, &p.names) else {
                tracing::debug!(
                    "UEX place not on the star map: {} ({})",
                    p.names[0],
                    p.system
                );
                continue;
            };
            // Two of UEX's places on one of ours: the first is its better
            // known half (stations come before outposts).
            if out.iter().any(|o| o.place == id) {
                continue;
            }
            out.push(StarServicesView {
                place: id.to_owned(),
                pads: p.pads,
                services: p.services,
                shops: (p.shops.into_iter())
                    .map(|s| StarShopView {
                        name: s.name,
                        sells: s.sells,
                    })
                    .collect(),
            });
        }
        out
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
