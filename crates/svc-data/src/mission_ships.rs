//! The ships missions can spawn, with the parts they carry: a source for
//! ship parts no shop sells. Reference framework (CONTRIBUTING module
//! rule 4), for the Items page.
//!
//! Built in the cook from sc-holotable's [`ShipSpawns`] and the stock mounts
//! of [`Acquisitions`], written beside it and loaded only when something
//! asks. The game has many records of one ship (a pirate's Cutlass, a
//! patrol's) that differ in their loadout: they are one [`MissionShip`]
//! here, and a part says how many of them carry it. The data says that a
//! ship is possible, never how likely, and whether a part can be taken off
//! a spawned ship is not in it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sc_holotable::Foundations;
use sc_holotable::acquisitions::{Acquisitions, ShipSpawns};
use sc_holotable::asset::{Datacore, Guid, LocaleMap, RecordCollection};
use sc_holotable::crafting::Blueprints;
use sc_holotable::loot::{LootTables, Lootables};
use sc_holotable::missions::Missions;
use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::ships::ShipsIndex;

/// The kinds of part worth taking a ship for. Missiles, racks, gimbals and
/// turrets are left out: every ship has a dozen, and most turrets fit no
/// other ship.
const PARTS: &[&str] = &[
    "Shield",
    "PowerPlant",
    "Cooler",
    "QuantumDrive",
    "JumpDrive",
    "Radar",
    "WeaponGun",
    "WeaponMining",
    "TractorBeam",
    "SalvageHead",
    "SalvageModifier",
];

/// The mission ships of one build.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MissionShips {
    /// The missions that spawn any of them
    /// ([`MissionEntry::mission_id`](crate::MissionEntry::mission_id)).
    pub missions: Vec<String>,
    /// By name.
    pub ships: Vec<MissionShip>,
}

/// Every record of one name that a mission can spawn and that carries a
/// part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionShip {
    pub name: String,
    /// "Medium Fighter", as the game words it.
    pub role: Option<String>,
    /// How many records there are, each with its own loadout.
    pub loadouts: u32,
    /// The parts ([`PARTS`]) in ports a player can change: item record GUID
    /// and how many of the loadouts carry it.
    pub parts: Vec<(String, u32)>,
    /// Indexes into [`MissionShips::missions`].
    pub missions: Vec<u32>,
}

/// One spawned record with a part, before those of a name are folded.
struct Spawned {
    name: String,
    role: Option<String>,
    parts: BTreeSet<String>,
    missions: BTreeSet<String>,
}

/// `entry_of` maps a contract to the catalog entry it is pooled into. Empty
/// without the p4k: the vehicles are read from it.
pub(crate) fn build_mission_ships(
    datacore: &Datacore,
    foundations: &Foundations,
    locale: &LocaleMap,
    missions: &Missions,
    entry_of: &HashMap<Guid, String>,
    ships: &ShipsIndex,
) -> MissionShips {
    let spawns = ShipSpawns::build(missions, &ships.vehicles);
    // Only the mounts are read: the other sources have their own indexes,
    // so what feeds those stays empty.
    let acquisitions = Acquisitions::build(
        datacore,
        &ships.vehicles,
        &ships.containers,
        &Blueprints::default(),
        missions,
        &spawns,
        &LootTables::new(),
        &Lootables::new(),
    );
    let mut parts: HashMap<Guid, BTreeSet<String>> = HashMap::new();
    for (item, a) in acquisitions.iter() {
        let part = foundations
            .items
            .get(item)
            .is_some_and(|i| PARTS.contains(&i.item_type.as_dcb_str()));
        if !part {
            continue;
        }
        for m in a.mounts.iter().filter(|m| m.editable) {
            if spawns.contains(&m.vehicle) {
                parts.entry(m.vehicle).or_default().insert(item.to_string());
            }
        }
    }
    let spawned = spawns.iter().filter_map(|(ship, slots)| {
        let parts = parts.remove(ship)?;
        let name = missions
            .ships
            .display_name(ship, &foundations.items, locale)
            .map(catalog::one_line)
            .filter(|n| catalog::readable(n))?;
        let role = ships
            .vehicles
            .get(ship)
            .and_then(|v| locale.resolve(v.role_key.as_ref()?))
            .map(catalog::one_line)
            .filter(|r| catalog::readable(r));
        Some(Spawned {
            name,
            role,
            parts,
            missions: slots
                .iter()
                .filter_map(|s| entry_of.get(&s.mission).cloned())
                .collect(),
        })
    });
    let out = fold(spawned.collect());
    tracing::info!(
        records = spawns.len(),
        ships = out.ships.len(),
        missions = out.missions.len(),
        "mission ships built"
    );
    out
}

/// One [`MissionShip`] per name.
fn fold(spawned: Vec<Spawned>) -> MissionShips {
    let mut by_name: BTreeMap<String, Vec<Spawned>> = BTreeMap::new();
    for s in spawned {
        by_name.entry(s.name.clone()).or_default().push(s);
    }
    let missions: Vec<String> = by_name
        .values()
        .flatten()
        .flat_map(|s| s.missions.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let at: HashMap<&str, u32> = missions.iter().map(String::as_str).zip(0..).collect();
    let ships = by_name
        .into_iter()
        .map(|(name, records)| {
            let mut parts: BTreeMap<&str, u32> = BTreeMap::new();
            for part in records.iter().flat_map(|r| &r.parts) {
                *parts.entry(part).or_default() += 1;
            }
            let from: BTreeSet<u32> = records
                .iter()
                .flat_map(|r| &r.missions)
                .map(|m| at[m.as_str()])
                .collect();
            MissionShip {
                name,
                role: records.iter().filter_map(|r| r.role.clone()).min(),
                loadouts: records.len() as u32,
                parts: parts.into_iter().map(|(p, n)| (p.to_owned(), n)).collect(),
                missions: from.into_iter().collect(),
            }
        })
        .collect();
    MissionShips { missions, ships }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawned(name: &str, parts: &[&str], missions: &[&str]) -> Spawned {
        let set = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect();
        Spawned {
            name: name.into(),
            role: None,
            parts: set(parts),
            missions: set(missions),
        }
    }

    #[test]
    fn records_of_one_name_are_one_ship() {
        let out = fold(vec![
            spawned("Drake Cutlass Black", &["js400", "chernykh"], &["m2", "m1"]),
            spawned("Aegis Gladius", &["polar"], &["m3"]),
            spawned("Drake Cutlass Black", &["chernykh"], &["m2"]),
        ]);
        assert_eq!(out.missions, ["m1", "m2", "m3"]);
        assert_eq!(out.ships.len(), 2);
        assert_eq!(out.ships[0].name, "Aegis Gladius");
        assert_eq!(out.ships[0].missions, [2]);
        let cutlass = &out.ships[1];
        assert_eq!(cutlass.loadouts, 2);
        assert_eq!(
            cutlass.parts,
            [("chernykh".to_owned(), 2), ("js400".to_owned(), 1)]
        );
        assert_eq!(cutlass.missions, [0, 1]);
    }
}
