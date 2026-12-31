//! The Items page: every item a player can get, with where it comes from.
//! App framework (CONTRIBUTING module rule 4): svc-data folds the items,
//! this joins what each can be got from, namely the cached UEX prices, the
//! recipes, the missions' item rewards, the loot tables and the ships
//! missions spawn, which have a tab of their own. Everything read here is
//! on disk already, so no command touches the network.
//!
//! What you hold and whether you own a blueprint are the modules' to add,
//! on the page.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use svc_data::RecordCollection;
use svc_data::catalog::{self, Listed};
use svc_data::{BlueprintIndex, CookedData, LootIndex, MissionShip, MissionShips};
use tauri::{AppHandle, Manager};
use tauri_plugin_sc_render::ScRenderExt;

use crate::AppState;
use crate::data::{cooked_for, install_for};
use crate::error::AppError;

/// A way to get an item, in the order the page shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CatalogSource {
    Shop,
    Market,
    Craft,
    Reward,
    Loot,
    /// Carried by a ship some mission can spawn.
    Ship,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub items: Vec<CatalogItemView>,
    /// Where items are sold and found; items point into it.
    pub places: Vec<CatalogPlaceView>,
    /// The kinds of loot container; items point into it.
    pub boxes: Vec<CatalogBoxNameView>,
    /// When the shop prices were fetched, Unix seconds; null: never, so no
    /// item shows a shop or the player market.
    pub prices_at: Option<f64>,
}

/// A place with shops, or a kind of site with loot.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPlaceView {
    /// `Shop` or `Loot`.
    pub source: CatalogSource,
    pub name: String,
    pub system: String,
    /// The planet or moon it is at; empty for a station beside none, and
    /// for a kind of site with places on several.
    pub body: String,
    /// How many places of the kind there are; 1 for a place with shops.
    pub places: u32,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogBoxNameView {
    pub name: Option<String>,
    /// A corpse or a person, not a box.
    pub body: bool,
}

/// What a list row needs of an item's recipe.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRecipeView {
    pub blueprint: String,
    pub seconds: Option<f32>,
}

/// One item of the list. Colourways share `family`.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItemView {
    /// Every game record that is this item; the first names it in the URL.
    pub guids: Vec<String>,
    pub name: String,
    pub item_type: String,
    /// 1 (A) to 4 (D) on ship parts; 0 without one.
    pub grade: i32,
    pub maker: Option<String>,
    /// The list's column: a size, an armour class, a weapon type.
    pub stat: Option<String>,
    pub note: Option<String>,
    pub family: String,
    pub family_name: String,
    /// What sets it apart in its family; null for the plain one.
    pub label: Option<String>,
    pub sources: Vec<CatalogSource>,
    /// The `places` that sell it with the lowest price there, aUEC, the
    /// cheapest first.
    pub shops: Vec<(u32, f64)>,
    pub market: Option<CatalogMarketView>,
    pub craft: Option<CatalogRecipeView>,
    /// The `places` it drops at, the best first: the chance one box yields
    /// it, 0 to 1, and which of `boxes` that is.
    pub loot: Vec<(u32, f32, Option<u32>)>,
    /// How many kinds of ship missions spawn carry it.
    pub ships: u32,
}

/// One item opened: its facts and every source in full.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDetailView {
    pub facts: Vec<CatalogFactView>,
    /// Cheapest first.
    pub shops: Vec<CatalogShopView>,
    pub market: Option<CatalogMarketView>,
    pub craft: Option<CatalogCraftView>,
    /// Titles of the missions that hand it out.
    pub rewards: Vec<String>,
    /// Best chance first.
    pub loot: Vec<CatalogLootView>,
    /// The ships missions spawn that carry it, the most missions first.
    pub ships: Vec<CatalogCarrierView>,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFactView {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogShopView {
    pub terminal: String,
    /// The [`CatalogPlaceView`] it is at.
    pub place: String,
    pub system: String,
    /// aUEC.
    pub price: f64,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMarketView {
    /// aUEC, the average asked.
    pub price: f64,
    pub listings: u32,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogCraftView {
    pub blueprint: String,
    /// What the Crafting page opens (`/crafting?sel=`).
    pub family: String,
    pub seconds: Option<f32>,
    /// How many missions give the blueprint.
    pub missions: u32,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogLootView {
    /// A kind of site ("Farro Data Center"), or one place's own name.
    pub name: String,
    /// The [`CatalogPlaceView`] it is of.
    pub kind: String,
    pub system: String,
    pub places: u32,
    /// The planet or moon all of them stand on, else their system.
    pub at: String,
    pub on_body: bool,
    /// Where they are on the star map, each place once; empty when the map
    /// has none of them.
    pub on_map: Vec<String>,
    /// The kinds of container that can hold it, best chance first; never
    /// empty.
    pub boxes: Vec<CatalogBoxView>,
    /// The same places by where they stand and by chance; empty when that
    /// says nothing more.
    pub spots: Vec<CatalogSpotView>,
}

/// One kind of container at a loot site.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogBoxView {
    /// What [`catalog_box`] draws it from; null when it has no picture.
    pub picture: Option<u32>,
    pub name: Option<String>,
    /// A corpse or a person, not a box.
    pub body: bool,
    /// The chance one of them yields the item, 0 to 1: at the worst of the
    /// places and at the best.
    pub low: f32,
    pub high: f32,
}

/// A container to draw, and the install its files are read from.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct CatalogBoxScene {
    pub scene: sc_render::SceneItem,
    pub install: Option<String>,
}

/// The places of a loot site on one planet or moon, with one chance.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSpotView {
    pub at: String,
    pub names: Vec<String>,
    /// How many carry nothing but the site's name.
    pub unmarked: u32,
    pub chance: f32,
}

/// A ship missions spawn that carries the opened item.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogCarrierView {
    /// The ship, as the Mission ships tab lists it.
    pub name: String,
    /// How many of its `loadouts` carry the item.
    pub carrying: u32,
    pub loadouts: u32,
    pub missions: u32,
}

/// The Mission ships tab. Ships point into `parts` and `missions`: a part
/// is on many ships and a mission spawns many.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogShipsView {
    /// By name.
    pub ships: Vec<CatalogShipView>,
    pub parts: Vec<CatalogPartView>,
    /// Each title of a faction once.
    pub missions: Vec<CatalogMissionView>,
    /// When the shop prices were fetched, Unix seconds; null: never, so
    /// nothing is known to be sold or not.
    pub prices_at: Option<f64>,
}

/// Every record of one ship that a mission can spawn.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogShipView {
    pub name: String,
    pub role: Option<String>,
    /// How many loadouts the game has of it.
    pub loadouts: u32,
    pub parts: Vec<CatalogShipPartView>,
    /// Indexes into the view's `missions`.
    pub missions: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogShipPartView {
    /// Index into the view's `parts`.
    pub part: u32,
    /// How many of the ship's loadouts carry it.
    pub carrying: u32,
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPartView {
    /// The item's first record: what `/catalog?sel=` opens.
    pub guid: String,
    pub name: String,
    pub item_type: String,
    /// Its size, "S2".
    pub stat: Option<String>,
    /// The cheapest shop's price, aUEC; null: no shop sells it.
    pub price: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMissionView {
    pub title: String,
    pub faction: Option<String>,
}

/// The game data a catalog question reads. A build cooked before the
/// recipes, the loot or the mission ships existed answers without them.
struct Reference {
    cooked: Arc<CookedData>,
    blueprints: Option<Arc<BlueprintIndex>>,
    loot: Option<Arc<LootIndex>>,
    ships: Option<Arc<MissionShips>>,
}

async fn reference(app: &AppHandle, channel: &str) -> Result<Reference, AppError> {
    let cooked = cooked_for(app, channel).await?;
    let install = install_for(app, channel).await?;
    let data = app.state::<AppState>().data.clone();
    tauri::async_runtime::spawn_blocking(move || Reference {
        cooked,
        blueprints: data.blueprints(&install),
        loot: data.loot(&install),
        ships: data.mission_ships(&install),
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// The shops selling any record of an item, cheapest first. UEX knows some
/// records only by name, so two of them can answer with the same shop.
pub(crate) fn shops_of(
    prices: &svc_uex::Index,
    guids: &[String],
    name: &str,
) -> Vec<svc_uex::Offer> {
    let mut seen: HashSet<(String, u64)> = HashSet::new();
    let mut out: Vec<svc_uex::Offer> = guids
        .iter()
        .flat_map(|g| prices.item(g, name).buy)
        .filter(|o| seen.insert((o.terminal.clone(), o.price.to_bits())))
        .collect();
    out.sort_by(|a, b| {
        a.price
            .total_cmp(&b.price)
            .then_with(|| a.terminal.cmp(&b.terminal))
    });
    out
}

/// What players ask for it: the record with the most listings.
fn market_of(prices: &svc_uex::Index, guids: &[String], name: &str) -> Option<CatalogMarketView> {
    guids
        .iter()
        .filter_map(|g| crate::plans::market_offer(prices, g, name))
        .max_by_key(|m| m.listings)
        .map(|m| CatalogMarketView {
            price: m.price,
            listings: m.listings,
        })
}

/// Where an offer is. UEX words the place smallest first ("Area 18", then
/// ArcCorp, then Stanton); a terminal it does not place is its own.
fn place_of(o: &svc_uex::Offer) -> CatalogPlaceView {
    let parts: Vec<&str> = o
        .place
        .split(" \u{b7} ")
        .filter(|p| !p.is_empty())
        .collect();
    let (name, body, system) = match parts[..] {
        [] => (&*o.terminal, "", ""),
        [name] => (name, "", name),
        [name, system] => (name, "", system),
        [name, body, .., system] => (name, body, system),
    };
    CatalogPlaceView {
        source: CatalogSource::Shop,
        name: name.to_owned(),
        system: system.to_owned(),
        body: body.to_owned(),
        places: 1,
    }
}

/// The places of a list, each once.
#[derive(Default)]
struct Places {
    all: Vec<CatalogPlaceView>,
    slot: HashMap<(String, String), u32>,
}

impl Places {
    /// The place of each offer with its lowest price; `offers` are cheapest
    /// first.
    fn sellers(&mut self, offers: &[svc_uex::Offer]) -> Vec<(u32, f64)> {
        let mut out: Vec<(u32, f64)> = Vec::new();
        for o in offers {
            let place = place_of(o);
            let all = &mut self.all;
            let at = *self
                .slot
                .entry((place.name.clone(), place.system.clone()))
                .or_insert_with(|| {
                    all.push(place);
                    all.len() as u32 - 1
                });
            if !out.iter().any(|(p, _)| *p == at) {
                out.push((at, o.price));
            }
        }
        out
    }
}

/// Every title a mission shows, once per faction, and where each of
/// `spawned`'s missions is in it.
fn mission_titles(
    cooked: &CookedData,
    spawned: &MissionShips,
) -> (Vec<CatalogMissionView>, Vec<u32>) {
    let by_id: HashMap<&str, &svc_data::MissionEntry> = cooked
        .missions
        .iter()
        .map(|m| (m.mission_id.as_str(), m))
        .collect();
    let mut views: Vec<CatalogMissionView> = Vec::new();
    let mut slot: HashMap<CatalogMissionView, u32> = HashMap::new();
    let at = spawned
        .missions
        .iter()
        .map(|id| {
            let entry = by_id.get(id.as_str());
            let view = CatalogMissionView {
                title: entry
                    .map_or(catalog::UNTITLED, |m| catalog::mission_title(m))
                    .to_owned(),
                faction: entry.and_then(|m| m.faction.as_ref()?.name.clone()),
            };
            *slot.entry(view.clone()).or_insert_with(|| {
                views.push(view);
                views.len() as u32 - 1
            })
        })
        .collect();
    (views, at)
}

/// The missions of a ship as `at` places them, each once.
fn missions_of(ship: &MissionShip, at: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = ship.missions.iter().map(|m| at[*m as usize]).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// How many of a ship's loadouts carry any of `guids`. Two records of one
/// item can sit in one loadout, so never more than there are.
fn carrying(ship: &MissionShip, guids: &[String]) -> u32 {
    let sum: u32 = ship
        .parts
        .iter()
        .filter(|(part, _)| guids.contains(part))
        .map(|(_, n)| n)
        .sum();
    sum.min(ship.loadouts)
}

fn list(r: &Reference, prices: &svc_uex::Index, prices_at: Option<f64>) -> CatalogView {
    let rewards = catalog::rewards(&r.cooked);
    // Which ships carry a part, by their position.
    let mut carried: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, ship) in r.ships.iter().flat_map(|s| &s.ships).enumerate() {
        for (part, _) in &ship.parts {
            carried.entry(part).or_default().push(i);
        }
    }
    let seconds: HashMap<&str, Option<f32>> = r
        .blueprints
        .iter()
        .flat_map(|index| &index.blueprints)
        .map(|b| (b.guid.as_str(), b.craft_seconds))
        .collect();
    let sites = r
        .loot
        .as_deref()
        .map(|l| svc_data::loot_sites::LootSites::new(l, &r.cooked));
    // The kinds of site stand first, so a loot place is its kind's index.
    let mut places = Places::default();
    for kind in sites.iter().flat_map(|s| &s.kinds) {
        places.all.push(CatalogPlaceView {
            source: CatalogSource::Loot,
            name: kind.name.clone(),
            system: kind.system.clone(),
            body: kind.body.clone(),
            places: kind.places,
        });
    }
    let items = catalog::catalog(&r.cooked, r.blueprints.as_deref())
        .into_iter()
        .filter_map(|i| {
            let shops = places.sellers(&shops_of(prices, &i.guids, &i.name));
            let market = market_of(prices, &i.guids, &i.name);
            let loot: Vec<(u32, f32, Option<u32>)> = sites
                .iter()
                .flat_map(|s| s.best(&i.guids))
                .map(|b| (b.kind, b.chance, b.container))
                .collect();
            let ships: HashSet<usize> = i
                .guids
                .iter()
                .filter_map(|g| carried.get(g.as_str()))
                .flatten()
                .copied()
                .collect();
            let rewarded = i.guids.iter().any(|g| rewards.contains_key(g.as_str()));
            let sources: Vec<CatalogSource> = [
                (CatalogSource::Shop, !shops.is_empty()),
                (CatalogSource::Market, market.is_some()),
                (CatalogSource::Craft, i.blueprint.is_some()),
                (CatalogSource::Reward, rewarded),
                (CatalogSource::Loot, !loot.is_empty()),
                (CatalogSource::Ship, !ships.is_empty()),
            ]
            .into_iter()
            .filter_map(|(source, has)| has.then_some(source))
            .collect();
            if sources.is_empty() && catalog::listed(&i.item_type) != Some(Listed::All) {
                return None;
            }
            Some(CatalogItemView {
                guids: i.guids,
                name: i.name,
                item_type: i.item_type,
                grade: i.grade,
                maker: i.maker,
                stat: i.stat,
                note: i.note,
                family: i.family,
                family_name: i.family_name,
                label: i.label,
                sources,
                shops,
                market,
                craft: i.blueprint.map(|(blueprint, _)| CatalogRecipeView {
                    seconds: seconds.get(blueprint.as_str()).copied().flatten(),
                    blueprint,
                }),
                loot,
                ships: ships.len() as u32,
            })
        })
        .collect();
    CatalogView {
        items,
        places: places.all,
        boxes: r
            .loot
            .iter()
            .flat_map(|l| &l.containers)
            .map(|c| CatalogBoxNameView {
                name: c.name(),
                body: c.body,
            })
            .collect(),
        prices_at,
    }
}

/// Every item the Items page lists, by name. **No network, no gate.**
#[tauri::command]
#[specta::specta]
pub(crate) async fn catalog_items(
    app: AppHandle,
    channel: String,
) -> Result<CatalogView, AppError> {
    let r = reference(&app, &channel).await?;
    let uex = app.state::<AppState>().uex.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = uex.item_snapshot();
        let prices_at = uex.fetched_at().map(|t| t as f64);
        list(&r, &svc_uex::Index::new(&snapshot), prices_at)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// The ships missions spawn, with the parts they carry. **No network, no
/// gate.**
#[tauri::command]
#[specta::specta]
pub(crate) async fn catalog_ships(
    app: AppHandle,
    channel: String,
) -> Result<CatalogShipsView, AppError> {
    let r = reference(&app, &channel).await?;
    let uex = app.state::<AppState>().uex.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = uex.item_snapshot();
        let prices_at = uex.fetched_at().map(|t| t as f64);
        ships(&r, &svc_uex::Index::new(&snapshot), prices_at)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

fn ships(r: &Reference, prices: &svc_uex::Index, prices_at: Option<f64>) -> CatalogShipsView {
    let empty = MissionShips::default();
    let spawned = r.ships.as_deref().unwrap_or(&empty);
    let (missions, at) = mission_titles(&r.cooked, spawned);
    let items = catalog::catalog(&r.cooked, r.blueprints.as_deref());
    let item_of: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .flat_map(|(i, item)| item.guids.iter().map(move |g| (g.as_str(), i)))
        .collect();
    let mut parts: Vec<CatalogPartView> = Vec::new();
    let mut slot: HashMap<usize, u32> = HashMap::new();
    let ships = spawned
        .ships
        .iter()
        .map(|ship| {
            let mut on: Vec<CatalogShipPartView> = Vec::new();
            for (guid, _) in &ship.parts {
                // A part without a readable name is in no list.
                let Some(&i) = item_of.get(guid.as_str()) else {
                    continue;
                };
                let item = &items[i];
                let part = *slot.entry(i).or_insert_with(|| {
                    parts.push(CatalogPartView {
                        guid: item.guids[0].clone(),
                        name: item.name.clone(),
                        item_type: item.item_type.clone(),
                        stat: item.stat.clone(),
                        price: shops_of(prices, &item.guids, &item.name)
                            .first()
                            .map(|o| o.price),
                    });
                    parts.len() as u32 - 1
                });
                if !on.iter().any(|p| p.part == part) {
                    on.push(CatalogShipPartView {
                        part,
                        carrying: carrying(ship, &item.guids),
                    });
                }
            }
            CatalogShipView {
                name: ship.name.clone(),
                role: ship.role.clone(),
                loadouts: ship.loadouts,
                parts: on,
                missions: missions_of(ship, &at),
            }
        })
        .collect();
    CatalogShipsView {
        ships,
        parts,
        missions,
        prices_at,
    }
}

/// The ships that carry any of `guids`, the most missions first.
fn carriers(r: &Reference, guids: &[String]) -> Vec<CatalogCarrierView> {
    let Some(spawned) = r.ships.as_deref() else {
        return Vec::new();
    };
    let (_, at) = mission_titles(&r.cooked, spawned);
    let mut out: Vec<CatalogCarrierView> = spawned
        .ships
        .iter()
        .filter_map(|ship| {
            let carrying = carrying(ship, guids);
            (carrying > 0).then(|| CatalogCarrierView {
                name: ship.name.clone(),
                carrying,
                loadouts: ship.loadouts,
                missions: missions_of(ship, &at).len() as u32,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.missions
            .cmp(&a.missions)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// One item of the list, opened: `guids` and `name` as its row carries
/// them. **No network, no gate.**
#[tauri::command]
#[specta::specta]
pub(crate) async fn catalog_item(
    app: AppHandle,
    channel: String,
    guids: Vec<String>,
    name: String,
) -> Result<CatalogDetailView, AppError> {
    let r = reference(&app, &channel).await?;
    let uex = app.state::<AppState>().uex.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snapshot = uex.item_snapshot();
        detail(&r, &svc_uex::Index::new(&snapshot), &guids, &name)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

fn box_view(r: &Reference, b: &svc_data::SiteBox) -> CatalogBoxView {
    let kind = r
        .loot
        .as_ref()
        .zip(b.container)
        .and_then(|(l, i)| l.containers.get(i as usize));
    CatalogBoxView {
        picture: b
            .container
            .filter(|_| kind.is_some_and(|k| k.look.is_some())),
        name: kind.and_then(|k| k.name()),
        body: kind.is_some_and(|k| k.body),
        low: b.low,
        high: b.high,
    }
}

/// How a container stands in its picture: a little turned and from above,
/// so its lid shows. The inventory would show it flat from the front.
const STANDS: sc_render::Pose = sc_render::Pose {
    offset: [0.0, 215.0, 0.0],
    elevation: 24.0,
};

/// A container by its [`CatalogBoxView::picture`], for the page to draw
/// from the files in the local install. **No network, no gate.**
#[tauri::command]
#[specta::specta]
pub(crate) async fn catalog_box(
    app: AppHandle,
    channel: String,
    picture: u32,
) -> Result<CatalogBoxScene, AppError> {
    let r = reference(&app, &channel).await?;
    let install = install_for(&app, &channel).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let missing = || AppError::Config("this build has no such container".into());
        let loot = r.loot.as_ref().ok_or_else(missing)?;
        let kind = loot.containers.get(picture as usize).ok_or_else(missing)?;
        let look = kind.look.as_ref().ok_or_else(missing)?;
        let items = r.cooked.holotable.items.as_ref().ok_or_else(missing)?;
        let item = items.get(&kind.guid).ok_or_else(missing)?;
        // Taken per call and dropped with it, as the ship holo does.
        let index = app.state::<AppState>().data.asset_index_file(&install);
        let assets = app
            .sc_render()
            .assets_at_indexed(&install.p4k_path, &index)
            .map_err(AppError::Internal)?;
        let mut scene = sc_render::SceneItem::new(
            &look.scene,
            item,
            &look.visual,
            &loot.view,
            &sc_render::Fallback {
                item: STANDS,
                character: STANDS,
            },
            kind.name().unwrap_or_default(),
            |g| g.to_string(),
        );
        scene.offset = STANDS.offset;
        scene.elevation = STANDS.elevation;
        Ok(CatalogBoxScene {
            scene,
            install: assets.install().map(str::to_owned),
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

fn detail(
    r: &Reference,
    prices: &svc_uex::Index,
    guids: &[String],
    name: &str,
) -> CatalogDetailView {
    let sites = r
        .loot
        .as_deref()
        .map(|l| svc_data::loot_sites::loot_sites(l, &r.cooked, guids))
        .unwrap_or_default();
    // Made in some milliseconds, so only for an item that needs it.
    let map = (!sites.is_empty()).then(|| r.cooked.star_map());
    let on_map = |guids: &[String]| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in guids
            .iter()
            .filter_map(|g| r.cooked.star_place(map.as_ref()?, g))
        {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    };
    let blueprints = r.blueprints.as_deref();
    let blueprint = blueprints.and_then(|index| {
        index.blueprints.iter().find(|b| {
            b.entity_guid
                .as_ref()
                .is_some_and(|entity| guids.contains(entity))
        })
    });
    let given = catalog::rewards(&r.cooked);
    let mut rewards: Vec<String> = guids
        .iter()
        .filter_map(|g| given.get(g.as_str()))
        .flatten()
        .map(|t| (*t).to_owned())
        .collect();
    rewards.sort_unstable();
    rewards.dedup();
    CatalogDetailView {
        facts: guids
            .first()
            .map(|g| catalog::facts(&r.cooked, blueprints, g))
            .unwrap_or_default()
            .into_iter()
            .map(|f| CatalogFactView {
                label: f.label.to_owned(),
                value: f.value,
            })
            .collect(),
        shops: shops_of(prices, guids, name)
            .into_iter()
            .map(|o| {
                let CatalogPlaceView { name, system, .. } = place_of(&o);
                CatalogShopView {
                    place: name,
                    system,
                    terminal: o.terminal,
                    price: o.price,
                }
            })
            .collect(),
        market: market_of(prices, guids, name),
        craft: blueprint.map(|b| CatalogCraftView {
            blueprint: b.guid.clone(),
            family: b.family.clone(),
            seconds: b.craft_seconds,
            missions: b.granted_by.len() as u32,
        }),
        rewards,
        loot: sites
            .into_iter()
            .map(|l| CatalogLootView {
                on_map: on_map(&l.guids),
                name: l.name,
                kind: l.kind,
                system: l.system,
                places: l.places,
                at: l.at,
                on_body: l.on_body,
                boxes: l.boxes.iter().map(|b| box_view(r, b)).collect(),
                spots: l
                    .spots
                    .into_iter()
                    .map(|s| CatalogSpotView {
                        at: s.at,
                        names: s.names,
                        unmarked: s.unmarked,
                        chance: s.chance,
                    })
                    .collect(),
            })
            .collect(),
        ships: carriers(r, guids),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(terminal: &str, place: &str, price: f64) -> svc_uex::Offer {
        svc_uex::Offer {
            terminal: terminal.into(),
            place: place.into(),
            price,
            updated: 0,
        }
    }

    #[test]
    fn a_shop_is_at_the_smallest_place_named() {
        let read = |place: &str| {
            let p = place_of(&offer("Dumper's", place, 1.0));
            (p.name, p.body, p.system)
        };
        let of = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        assert_eq!(
            read("Area 18 \u{b7} ArcCorp \u{b7} Stanton"),
            of("Area 18", "ArcCorp", "Stanton")
        );
        assert_eq!(
            read("Pyro Gateway (Nyx) \u{b7} Nyx"),
            of("Pyro Gateway (Nyx)", "", "Nyx")
        );
        assert_eq!(read(""), of("Dumper's", "", ""));
    }

    #[test]
    fn a_place_sells_at_its_lowest_price() {
        let mut places = Places::default();
        let area = "Area 18 \u{b7} ArcCorp \u{b7} Stanton";
        let first = places.sellers(&[
            offer("Cubby", area, 90.0),
            offer(
                "Omega Pro",
                "New Babbage \u{b7} microTech \u{b7} Stanton",
                95.0,
            ),
            offer("Dumper's", area, 100.0),
        ]);
        assert_eq!(first, [(0, 90.0), (1, 95.0)]);
        // Another item in the same place points at the same one.
        assert_eq!(places.sellers(&[offer("Cubby", area, 5.0)]), [(0, 5.0)]);
        assert_eq!(places.all.len(), 2);
    }

    #[test]
    fn a_ship_counts_each_title_and_loadout_once() {
        let ship = MissionShip {
            name: "Drake Buccaneer".into(),
            role: None,
            loadouts: 3,
            parts: vec![("a".into(), 2), ("a-twin".into(), 2), ("b".into(), 1)],
            missions: vec![0, 1, 2],
        };
        // Missions 0 and 2 read the same to a player.
        assert_eq!(missions_of(&ship, &[4, 1, 4]), [1, 4]);
        assert_eq!(carrying(&ship, &["a".into(), "a-twin".into()]), 3);
        assert_eq!(carrying(&ship, &["b".into()]), 1);
        assert_eq!(carrying(&ship, &["c".into()]), 0);
    }
}
