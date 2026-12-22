//! The Items page: every item a player can get, with where it comes from.
//! App framework (CONTRIBUTING module rule 4): svc-data folds the items,
//! this joins what each can be got from, namely the cached UEX prices, the
//! recipes, the missions' item rewards and the loot tables. Everything read
//! here is on disk already, so no command touches the network.
//!
//! What you hold and whether you own a blueprint are the modules' to add,
//! on the page.

use std::collections::HashSet;
use std::sync::Arc;

use svc_data::catalog::{self, Listed};
use svc_data::{BlueprintIndex, CookedData, LootIndex};
use tauri::{AppHandle, Manager};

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
}

#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    pub items: Vec<CatalogItemView>,
    /// When the shop prices were fetched, Unix seconds; null: never, so no
    /// item shows a shop or the player market.
    pub prices_at: Option<f64>,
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
    /// The cheapest shop's price, else what players ask on average.
    pub price: Option<f64>,
    /// `price` is the player market's.
    pub asked: bool,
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
    /// The nearest place the terminal's own name doesn't say; empty when
    /// unknown.
    pub place: String,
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
    pub place: String,
    pub containers: u32,
    /// The chance one container yields it, 0 to 1.
    pub chance: f32,
}

/// The game data a catalog question reads. A build cooked before the
/// recipes or the loot existed answers without them.
struct Reference {
    cooked: Arc<CookedData>,
    blueprints: Option<Arc<BlueprintIndex>>,
    loot: Option<Arc<LootIndex>>,
}

async fn reference(app: &AppHandle, channel: &str) -> Result<Reference, AppError> {
    let cooked = cooked_for(app, channel).await?;
    let install = install_for(app, channel).await?;
    let data = app.state::<AppState>().data.clone();
    tauri::async_runtime::spawn_blocking(move || Reference {
        cooked,
        blueprints: data.blueprints(&install),
        loot: data.loot(&install),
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

/// The smallest place of an offer its terminal's name doesn't already say:
/// "Dumper's Area 18" is in ArcCorp. UEX words the place smallest first.
fn place_beside(terminal: &str, place: &str) -> String {
    place
        .split(" \u{b7} ")
        .find(|p| !p.is_empty() && !terminal.contains(p))
        .unwrap_or_default()
        .to_owned()
}

fn list(r: &Reference, prices: &svc_uex::Index) -> Vec<CatalogItemView> {
    let rewards = catalog::rewards(&r.cooked);
    catalog::catalog(&r.cooked, r.blueprints.as_deref())
        .into_iter()
        .filter_map(|i| {
            let shop = shops_of(prices, &i.guids, &i.name).first().map(|o| o.price);
            let asked = market_of(prices, &i.guids, &i.name).map(|m| m.price);
            let any = |has: &dyn Fn(&str) -> bool| i.guids.iter().any(|g| has(g));
            let sources: Vec<CatalogSource> = [
                (CatalogSource::Shop, shop.is_some()),
                (CatalogSource::Market, asked.is_some()),
                (CatalogSource::Craft, i.blueprint.is_some()),
                (CatalogSource::Reward, any(&|g| rewards.contains_key(g))),
                (
                    CatalogSource::Loot,
                    any(&|g| r.loot.as_ref().is_some_and(|l| !l.get(g).is_empty())),
                ),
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
                price: shop.or(asked),
                asked: shop.is_none() && asked.is_some(),
            })
        })
        .collect()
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
        CatalogView {
            items: list(&r, &svc_uex::Index::new(&snapshot)),
            prices_at: uex.fetched_at().map(|t| t as f64),
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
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

fn detail(
    r: &Reference,
    prices: &svc_uex::Index,
    guids: &[String],
    name: &str,
) -> CatalogDetailView {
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
            .map(|o| CatalogShopView {
                place: place_beside(&o.terminal, &o.place),
                terminal: o.terminal,
                price: o.price,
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
        loot: r
            .loot
            .as_deref()
            .map(|l| catalog::loot_places(l, guids))
            .unwrap_or_default()
            .into_iter()
            .map(|l| CatalogLootView {
                place: l.place,
                containers: l.containers,
                chance: l.chance,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shop_names_the_place_its_terminal_does_not() {
        assert_eq!(
            place_beside("Dumper's Area 18", "Area 18 \u{b7} ArcCorp \u{b7} Stanton"),
            "ArcCorp"
        );
        assert_eq!(
            place_beside("Omega Pro", "New Babbage \u{b7} microTech \u{b7} Stanton"),
            "New Babbage"
        );
        assert_eq!(place_beside("Somewhere", ""), "");
    }
}
