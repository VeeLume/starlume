//! The name and store picture of the ships a session was flown in, for the
//! Session card on Home and the Session Log's overview.
//!
//! Matching a vehicle class to its store picture needs the ship list, and
//! building that loads the cooked game data. Home must not do that for a
//! picture (CLAUDE.md "Memory": cooked data is evictable, and Home is the
//! page a hidden window comes back to), so an answer is kept on disk beside
//! the sessions and only a class seen for the first time loads anything.
//!
//! **No network.** Pictures come from what the Ships page's refresh already
//! downloaded; one that is not on disk is `None`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::AppState;

/// What a class was matched to.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    name: String,
    /// Its entry in the store list, if the store sells it.
    store_id: Option<u32>,
}

/// A ship as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct SessionShipView {
    pub name: String,
    /// Local path of its store picture, for `convertFileSrc`.
    pub picture: Option<String>,
}

fn known_path() -> PathBuf {
    crate::session::sessions_dir().join("ships.json")
}

/// The classes of `asked` that the game data knows, matched.
fn matched(
    cooked: &Arc<svc_data::CookedData>,
    store: &[(u32, &str)],
    asked: &[&String],
) -> BTreeMap<String, Known> {
    let rows = crate::ships::ship_rows(cooked);
    let ids = mod_ships::match_store(&rows, store);
    asked
        .iter()
        .filter_map(|class| {
            let base = mod_session::names::vehicle_base(class);
            let row = rows
                .iter()
                .find(|r| r.record_name.eq_ignore_ascii_case(base))?;
            let known = Known {
                name: row.name.clone(),
                store_id: ids.get(&row.guid).copied(),
            };
            Some(((*class).clone(), known))
        })
        .collect()
}

/// The ships with these classes, by class. A class no ship list knows (an
/// alien prototype, a ground vehicle the list leaves out) is missing.
#[tauri::command]
#[specta::specta]
pub(crate) async fn session_ships(
    app: AppHandle,
    channel: Option<String>,
    classes: Vec<String>,
) -> BTreeMap<String, SessionShipView> {
    let service = app.state::<AppState>().shipstore.clone();
    let mut known: BTreeMap<String, Known> = app_kit::load_json(&known_path());
    // A ship the store did not list yet is looked up again.
    let open: Vec<String> = classes
        .iter()
        .filter(|c| known.get(*c).is_none_or(|k| k.store_id.is_none()))
        .cloned()
        .collect();
    if !open.is_empty() {
        let channel = match channel {
            Some(channel) => Some(channel),
            None => crate::session_names::default_channel(&app).await,
        };
        let cooked = match channel {
            Some(channel) => crate::data::cooked_for(&app, &channel).await.ok(),
            None => None,
        };
        if let Some(cooked) = cooked {
            let lookup = service.clone();
            let found = tokio::task::spawn_blocking(move || {
                let cache = lookup.cached();
                let store: Vec<(u32, &str)> = cache
                    .iter()
                    .flat_map(|c| &c.ships)
                    .map(|s| (s.id, s.name.as_str()))
                    .collect();
                matched(&cooked, &store, &open.iter().collect::<Vec<_>>())
            })
            .await
            .unwrap_or_default();
            if found.iter().any(|(class, k)| known.get(class) != Some(k)) {
                known.extend(found);
                if let Err(e) = app_kit::save_json(&known_path(), &known) {
                    tracing::warn!("could not keep the session ships: {e}");
                }
            }
        }
    }
    let cache = service.cached();
    let picture = |id: u32| {
        let ship = cache.as_ref()?.ships.iter().find(|s| s.id == id)?;
        Some(service.image_path(ship)?.to_string_lossy().into_owned())
    };
    classes
        .into_iter()
        .filter_map(|class| {
            let k = known.get(&class)?;
            let view = SessionShipView {
                name: k.name.clone(),
                picture: k.store_id.and_then(picture),
            };
            Some((class, view))
        })
        .collect()
}
