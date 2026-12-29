//! The Map page: the star map, the places with floor plans, and one place's
//! plans.
//! App framework (CONTRIBUTING module rule 4): `svc-data` builds and keeps
//! them from the player's own install, and what there is at a place comes
//! from UEX's lists on disk, so no command touches the network.

use std::sync::Arc;

use svc_data::CookedData;
use svc_data::star_map::StarSpot;
use svc_maps::{Outside, OutsideShape, OutsideSpot, PlaceMap, Stands, StarIndex, StarMap};
use svc_uex::Service;
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::activity::{Activity, ActivityKind};
use crate::data::{cooked_for, install_for};
use crate::error::AppError;
use crate::session::Seen;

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

/// Where the player was last.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StarHereView {
    pub system: String,
    /// The place on the star map, or the body it was at; `None` in open
    /// space.
    pub place: Option<String>,
}

/// Where the player was last, by the Session Log; `None` while that module
/// is off, or when no session of late says anything the map knows.
#[tauri::command]
#[specta::specta]
pub(crate) async fn star_here(
    app: AppHandle,
    channel: String,
) -> Result<Option<StarHereView>, AppError> {
    let cooked = cooked_for(&app, &channel).await?;
    let seen = crate::session::last_seen(&app, &channel).await;
    if seen.is_empty() {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        last_spot(&cooked, &cooked.star_map(), &seen).map(|spot| StarHereView {
            system: spot.system,
            place: spot.place,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// The first of `seen` (the latest first) that is on the map. An area the
/// game data does not have (a facility made for a mission) is passed over:
/// the log names the body it is on before it. Leaving a place, it names the
/// body or the system one gets into, so an old station is never what is left.
pub(crate) fn last_spot(cooked: &CookedData, map: &StarIndex, seen: &[Seen]) -> Option<StarSpot> {
    let areas = cooked.areas();
    let places = cooked.place_names();
    seen.iter().find_map(|seen| match seen {
        Seen::Area(area) => cooked.star_spot(map, areas.get(area)?),
        Seen::Place(name) => match places.guid(name) {
            Some(guid) => cooked.star_spot(map, &guid),
            None => {
                let place = map.logged(name)?;
                Some(StarSpot {
                    system: map.system_of(place)?.to_owned(),
                    place: Some(place.to_owned()),
                })
            }
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where each filed session ended, and where that leaves the player.
    #[test]
    #[ignore = "needs STARLUME_REAL_CACHE, STARLUME_REAL_VERSION and STARLUME_SESSIONS"]
    fn filed_sessions_say_where_one_is() {
        let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: Default::default(),
            build_id: env("STARLUME_REAL_VERSION"),
            version: env("STARLUME_REAL_VERSION"),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        let cooked = (service.get_or_reload_fast(&install)).expect("a cooked snapshot");
        let map = cooked.star_map();
        let mut files: Vec<_> = (std::fs::read_dir(env("STARLUME_SESSIONS")).unwrap())
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().ends_with("Z.json"))
            .collect();
        files.sort();
        let seen: Vec<Vec<Seen>> = (files.iter().rev())
            .map(|file| app_kit::load_json::<mod_session::Session>(file))
            .filter(|s| s.sources.log)
            .map(|s| {
                let seen = crate::session::seen_in(&s, &s.areas);
                let spot = last_spot(&cooked, &map, &seen);
                let place = (spot.as_ref()).and_then(|s| map.name_of(s.place.as_deref()?));
                println!(
                    "{}: {place:?} in {:?}",
                    s.id,
                    spot.as_ref().map(|s| &s.system)
                );
                seen
            })
            .collect();
        let here = last_spot(
            &cooked,
            &map,
            &crate::session::newest_seen(seen.into_iter()),
        );
        let here = here.expect("a session with a place");
        println!(
            "here: {:?} in {}",
            here.place.and_then(|p| map.name_of(&p)),
            here.system
        );
    }
}
