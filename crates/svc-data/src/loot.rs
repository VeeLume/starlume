//! Where items drop: per item, the container fills that can yield it and
//! the places those containers sit. Reference framework (CONTRIBUTING
//! module rule 4), for Plans' Looting.
//!
//! Built in the cook from sc-holotable's simulated drops
//! ([`sc_holotable::loot::Drops`]) and written beside it; loaded only when
//! something asks, so it costs nothing while Plans is closed. Only drops in
//! a container placed on the star map are kept (NPC loot and mission
//! content have no place to send you), and place names are resolved here so
//! the file is self-contained.

use std::collections::{BTreeMap, HashMap, HashSet};

use sc_holotable::Foundations;
use sc_holotable::asset::{AssetSource, Datacore, Guid, LocaleMap, RecordCollection};
use sc_holotable::locations::LocationKind;
use sc_holotable::loot::{Drops, LootPlacements, LootTables, Lootables};
use serde::{Deserialize, Serialize};

use crate::names::real;

/// Simulated fills per lootable config: a chance below about `1 / RUNS`
/// may be missed.
const RUNS: u32 = 2_000;

/// The loot of one build.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootIndex {
    /// Every place a kept drop names; drops point into it.
    pub places: Vec<LootPlace>,
    /// By item record GUID, most likely first.
    pub items: HashMap<String, Vec<LootDrop>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootPlace {
    /// The `StarMapObject` GUID.
    pub guid: String,
    pub name: String,
}

/// The places where a container yields the item with one chance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootDrop {
    /// The chance one fill yields at least one.
    pub chance: f32,
    /// The places ([`LootIndex::places`] index) with how many such
    /// containers each has, most first. An item names a place once, under
    /// its best chance there.
    pub places: Vec<(u32, u32)>,
}

impl LootIndex {
    pub fn get(&self, item: &str) -> &[LootDrop] {
        self.items.get(item).map_or(&[], Vec::as_slice)
    }

    pub fn place(&self, index: u32) -> &LootPlace {
        &self.places[index as usize]
    }
}

/// Simulate the loot tables and keep what Plans can send you to. Empty
/// without the p4k: the containers' placements are read from it.
pub(crate) fn build_loot(
    datacore: &Datacore,
    foundations: &Foundations,
    locale: &LocaleMap,
    assets: Option<&AssetSource>,
) -> LootIndex {
    let Some(assets) = assets else {
        return LootIndex::default();
    };
    let tables = LootTables::build(datacore, &foundations.items, &foundations.tags);
    let lootables = Lootables::build(datacore, &tables);
    let placements = match LootPlacements::cook(assets, &lootables) {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!("loot placements unreadable ({e}); no loot index");
            return LootIndex::default();
        }
    };
    let drops = Drops::build(&tables, &lootables, &placements, &foundations.items, RUNS);
    let name_of = |g: &Guid| {
        let location = foundations.locations.get(g)?;
        let name = location.display_name(locale)?;
        if name.trim().is_empty() || name.starts_with('@') {
            return None;
        }
        // An outpost the game never named still stands on its moon.
        real(name)
            .or_else(|| {
                matches!(
                    location.kind,
                    LocationKind::Outpost | LocationKind::OutpostInvalidQt
                )
                .then_some("Unnamed outpost")
            })
            .map(str::to_owned)
    };
    index(&drops, name_of)
}

/// One item's fills, `(chance, places)`, as drops: the most likely first,
/// fills of the same chance as one, and each place only under its best
/// chance. Loot counts per outpost and per faction, so an item has dozens
/// of fills and most repeat a place at worse odds.
fn best_per_place(mut fills: Vec<(f32, Vec<(u32, u32)>)>) -> Vec<LootDrop> {
    fills.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut seen: HashSet<u32> = HashSet::new();
    let mut out = Vec::new();
    for same in fills.chunk_by(|a, b| a.0 == b.0) {
        let mut at: BTreeMap<u32, u32> = BTreeMap::new();
        for &(place, n) in same.iter().flat_map(|(_, places)| places) {
            if !seen.contains(&place) {
                *at.entry(place).or_default() += n;
            }
        }
        if at.is_empty() {
            continue;
        }
        seen.extend(at.keys());
        let mut places: Vec<(u32, u32)> = at.into_iter().collect();
        places.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        out.push(LootDrop {
            chance: same[0].0,
            places,
        });
    }
    out
}

/// Fold `drops` into the index, naming places with `name_of` (an unnamed
/// place is dropped; a drop left with none is too).
fn index(drops: &Drops, name_of: impl Fn(&Guid) -> Option<String>) -> LootIndex {
    let mut out = LootIndex::default();
    let mut slot: HashMap<Guid, Option<u32>> = HashMap::new();
    for (item, list) in drops.iter() {
        let mut fills = Vec::new();
        for drop in list {
            let source = drops.source(drop);
            let places: Vec<(u32, u32)> = source
                .places
                .iter()
                .filter_map(|(place, n)| {
                    let at = *slot.entry(*place).or_insert_with(|| {
                        let name = name_of(place)?;
                        out.places.push(LootPlace {
                            guid: place.to_string(),
                            name,
                        });
                        Some(out.places.len() as u32 - 1)
                    });
                    Some((at?, *n as u32))
                })
                .collect();
            fills.push((drop.chance as f32, places));
        }
        let kept = best_per_place(fills);
        if !kept.is_empty() {
            out.items.insert(item.to_string(), kept);
        }
    }
    tracing::info!(
        items = out.items.len(),
        places = out.places.len(),
        "loot index built"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_counts_once_at_its_best_chance() {
        let drops = best_per_place(vec![
            (0.02, vec![(0, 50), (2, 1)]),
            (0.10, vec![(0, 5), (1, 2)]),
            (0.10, vec![(1, 9)]),
            (0.01, vec![(1, 7)]),
        ]);
        assert_eq!(
            drops,
            [
                LootDrop {
                    chance: 0.10,
                    places: vec![(1, 11), (0, 5)],
                },
                LootDrop {
                    chance: 0.02,
                    places: vec![(2, 1)],
                },
            ]
        );
    }
}
