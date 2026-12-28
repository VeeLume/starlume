//! Ship reference data — sc-vehicles' vehicles (hull, ports, stock
//! loadouts), every entity's port container, the items' resource profiles,
//! the network rules, the ship component sheets and the item-port
//! modifiers, cooked into one serde bundle. Reference-catalog framework
//! data (CONTRIBUTING module rule 4): mod-ships builds loadouts, power
//! networks and flight figures against it, and never needs the raw
//! Datacore.
//!
//! The sc-vehicles and component types are serde already, so they cross
//! into the snapshot as they are. Two things are added beside them: each
//! listed vehicle's record name (search keys, a label when the locale has
//! none) and where its hull's ports are in flight ([`flight_frames`] reads
//! the hull geometry, which needs the live p4k: the cook passes it when it
//! can open it and leaves [`ShipsIndex::frames`] empty when it cannot, as
//! the mining cook does for the rock meshes).
//!
//! The ship guns ride along as sc-weapons' own sheets (serde since
//! sc-holotable v0.28): the DPS maths needs the whole sheet, which the
//! flat [`crate::weapons`] catalog entries don't carry.
//!
//! sc-vehicles and the component sheets are re-exported here, so mod-ships
//! computes against the snapshot without its own sc-holotable pin (the
//! one-pin rule).

use std::collections::HashMap;

use sc_holotable::asset::{AssetSource, CharacterDefinition, Datacore, Guid};
use serde::{Deserialize, Serialize};

pub use sc_holotable::asset::generated::{
    EItemSubType, EItemType, EMasterMode, ResourceNetworkResource,
};
pub use sc_holotable::items::{Item, ItemClass, Items};
pub use sc_holotable::locations::{JumpLink, QuantumTravel, Waypoint, Waypoints};
pub use sc_holotable::ship_components::*;
pub use sc_holotable::surface::AirDensity;
pub use sc_holotable::travel::{HopKind, Plan as TravelPlan, Route, StopId, Tour, Travel, Visit};
pub use sc_holotable::vehicles::*;
pub use sc_holotable::visuals::{Palettes, Scene, Visuals};
pub use sc_holotable::weapons::{LoadoutContext, ShipWeapon, SustainKind, WeaponPower};

/// The cooked ship bundle.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShipsIndex {
    /// Every entity with `VehicleComponentParams`: player ships, their
    /// variants and AI hulls. All of them, not just the ones a player owns:
    /// sc-vehicles reads any item `Vehicles` knows as a docked vehicle (its
    /// items stay off the parent's network), so a docked or fitting
    /// vehicle missing here would join its parent's network. ~4.9 MB of
    /// the cook on LIVE 4.10; a lib-side narrowing is planned upstream.
    pub vehicles: Vehicles,
    /// Every entity's own ports and default loadout: what an item brings
    /// below it when it is equipped.
    pub containers: PortContainers,
    /// Every item's resource states (power, coolant, signatures).
    pub profiles: ResourceProfiles,
    /// `ItemResourceNetworkGlobal`: plant modifiers, mode exclusions and the
    /// power-on distribution defaults. `None` when the record is missing.
    pub network: Option<NetworkParams>,
    /// Ship component sheets (shields, coolers, plants, quantum drives,
    /// thrusters, fuel tanks …).
    pub components: ShipComponents,
    /// Item-port modifiers (weapon regen and the like).
    pub modifiers: ItemportModifiers,
    /// The vehicles a player can own (base hulls, editions, reward ships)
    /// by record name, sorted.
    pub listed: Vec<VehicleEntry>,
    /// Where each of those vehicles' ports are and how they face in flight,
    /// by lower-case port name: what [`Flight::compute`] takes. Empty when
    /// the cook could not open the p4k.
    #[serde(default)]
    pub frames: HashMap<Guid, HashMap<String, Transform>>,
    /// Every ship gun's sheet (fire rate, damage, capacitor, heat):
    /// sc-weapons computes burst and sustained DPS from it under the power
    /// the network gives the gun ([`ShipWeapon::powered`]).
    #[serde(default)]
    pub guns: Vec<ShipWeapon>,
    /// What each player ship's interior places (lockers, weapon racks, suit
    /// lockers, the grids the stock tree doesn't carry), for
    /// [`Storage::compute`]. Empty when the cook could not open the p4k.
    #[serde(default)]
    pub interiors: HashMap<Guid, Vec<PlacedEntity>>,
    /// Every door's own HP (`SHealthComponentParams.Health`), by entity
    /// GUID: what a boarding party has to breach. Doors are `Door` items and
    /// the docking collars' `DockingAnimator` items that carry health (the
    /// Mk5's docking door, 13,500).
    #[serde(default)]
    pub door_health: HashMap<Guid, f32>,
    /// Where quantum travel can go: planets, moons, Lagrange and jump
    /// points, and the stations on them, with system-global positions
    /// (sc-locations, ~1 s from the system socpaks). Empty when the cook
    /// could not open the p4k.
    #[serde(default)]
    pub waypoints: Waypoints,
    /// The travel graph over those places: the bodies that block quantum
    /// travel, the jump links between systems and the tunnel (sc-travel).
    /// Plans orders its trips on it. Empty without the p4k.
    #[serde(default)]
    pub travel: Travel,
    /// How dense the air of each of its planets and moons is by height, by
    /// the body's GUID; those without air are missing. Empty without the p4k.
    #[serde(default)]
    pub air: HashMap<Guid, AirDensity>,
}

/// What the ship holo assembles a vehicle from, with any loadout. Kept out
/// of [`crate::CookedData`] in its own snapshot: only a holo needs it, so
/// it costs the normal load and the idle footprint nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShipVisuals {
    pub visuals: Visuals,
    pub palettes: Palettes,
}

impl ShipVisuals {
    /// Cook them from one parsed `Datacore`.
    pub(crate) fn build(datacore: &Datacore, items: &Items) -> Self {
        Self {
            visuals: Visuals::build(datacore, items),
            palettes: Palettes::build(datacore),
        }
    }

    /// `vehicle` (record `guid`) with `loadout` installed, for drawing.
    /// `None` when the vehicle has no geometry.
    pub fn assemble(
        &self,
        guid: &Guid,
        vehicle: &Vehicle,
        loadout: &[Mounted],
        assets: &AssetSource,
    ) -> Option<Scene> {
        scene(
            &self.visuals,
            &self.palettes,
            guid,
            vehicle,
            loadout,
            |path| CharacterDefinition::read(assets, path).map_err(|e| e.to_string()),
        )
    }
}

/// One listed vehicle: what a ship picker offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VehicleEntry {
    pub guid: Guid,
    /// DCB record name (`RSI_Constellation_Mk5_Centaurus`).
    pub record_name: String,
}

/// What a player can own and fit: base hulls, their editions and reward
/// ships ([`Vehicles::listed`] leaves the reward ships out; a loadout
/// manager needs them).
fn offered(v: &Vehicle) -> bool {
    matches!(
        v.listing,
        Listing::Base | Listing::Edition | Listing::Reward
    )
}

/// Cook the ship index from one parsed `Datacore`; `items` comes from the
/// foundations build the caller already paid for, `assets` (the live p4k,
/// when the cook could open it) feeds the port frames.
pub(crate) fn build_ships(
    datacore: &Datacore,
    items: &Items,
    assets: Option<&AssetSource>,
) -> ShipsIndex {
    let db = datacore.db();
    let (containers, vehicles, frames, interiors) = match assets {
        Some(a) => {
            // Port containers read XML loadouts too (sc-holotable v0.30:
            // 1,060 entities, the Hammerhead's grid behind its cargo door).
            let containers = PortContainers::build(datacore, a);
            let vehicles = Vehicles::build(datacore, items, &containers, a);
            // ~100–160 ms per hull read, and editions share their base's
            // hull (147 files for 246 ships on LIVE 4.10): read each once.
            // The animations say how a hull with turning engines flies.
            let mut by_hull: HashMap<_, HashMap<String, Transform>> = HashMap::new();
            let mut frames = HashMap::new();
            for (g, v) in vehicles.iter().filter(|(_, v)| offered(v)) {
                let Some(hull) = v.geometry.as_deref() else {
                    continue;
                };
                let read = by_hull
                    .entry((hull, v.animation_database.as_deref()))
                    .or_insert_with(|| flight_frames(a, v));
                if !read.is_empty() {
                    frames.insert(*g, read.clone());
                }
            }
            // What the interiors place (lockers, racks, cargo grids): the
            // socpaks are read once per set of object containers (~17 s for
            // all of them on LIVE 4.10; editions share their base's).
            let mut by_interior: HashMap<String, Vec<PlacedEntity>> = HashMap::new();
            let mut interiors = HashMap::new();
            for (g, v) in vehicles.iter().filter(|(_, v)| offered(v)) {
                if v.object_containers.is_empty() {
                    continue;
                }
                let key = format!("{:?}", v.object_containers);
                let read = by_interior
                    .entry(key)
                    .or_insert_with(|| Interior::read(a, v).entities);
                if !read.is_empty() {
                    interiors.insert(*g, read.clone());
                }
            }
            (containers, vehicles, frames, interiors)
        }
        None => {
            tracing::warn!("no p4k for the ship cook: no hulls, port frames or interiors");
            (
                PortContainers::new(),
                Vehicles::new(),
                HashMap::new(),
                HashMap::new(),
            )
        }
    };
    let mut listed: Vec<VehicleEntry> = vehicles
        .iter()
        .filter(|(_, v)| offered(v))
        .map(|(g, _)| VehicleEntry {
            guid: *g,
            record_name: db
                .record(g)
                .and_then(|r| {
                    r.name()
                        .map(|n| n.rsplit('.').next().unwrap_or(n).to_string())
                })
                .unwrap_or_default(),
        })
        .collect();
    listed.sort_by(|a, b| a.record_name.cmp(&b.record_name));
    let healths = ComponentHealths::build(datacore);
    let door_health = items
        .iter()
        .filter(|(_, i)| matches!(i.item_type, EItemType::Door | EItemType::DockingAnimator))
        .filter_map(|(g, _)| Some((*g, healths.get(g)?.health)))
        .filter(|(_, hp)| *hp > 0.0)
        .collect();
    let (waypoints, travel, air) = assets
        .and_then(|a| {
            use sc_holotable::locations::{
                Bodies, JumpLinks, Locations, ObjectContainers, Universe,
            };
            let oc = ObjectContainers::systems(a, 1)
                .inspect_err(|e| tracing::warn!("no system object containers: {e}"))
                .ok()?;
            let locations = Locations::build(datacore.records());
            let waypoints = Waypoints::build(&Universe::join(locations.clone(), oc));
            // ~2 s and ~1 s from the system socpaks (sc-holotable v0.53).
            let bodies = Bodies::build(a, &locations)
                .inspect_err(|e| tracing::warn!("no bodies for travel: {e}"))
                .unwrap_or_default();
            let links = JumpLinks::build(a)
                .inspect_err(|e| tracing::warn!("no jump links for travel: {e}"))
                .unwrap_or_default();
            let travel = Travel::build(datacore, &waypoints, &bodies, &links);
            let air = air_of(a, datacore, &bodies);
            Some((waypoints, travel, air))
        })
        .unwrap_or_default();
    ShipsIndex {
        door_health,
        waypoints,
        travel,
        air,
        profiles: ResourceProfiles::build(datacore),
        network: NetworkParams::build(datacore),
        components: ShipComponents::build(datacore, items),
        modifiers: ItemportModifiers::build(datacore),
        guns: sc_holotable::weapons::iter_ship_weapons(datacore, items).collect(),
        vehicles,
        containers,
        listed,
        frames,
        interiors,
    }
}

/// The air of every body that has some.
fn air_of(
    assets: &AssetSource,
    datacore: &Datacore,
    bodies: &sc_holotable::locations::Bodies,
) -> HashMap<Guid, AirDensity> {
    let start = std::time::Instant::now();
    let ecosystems = match sc_holotable::surface::Ecosystems::build(assets) {
        Ok(ecosystems) => ecosystems,
        Err(e) => {
            tracing::warn!("no air of planets and moons: {e}");
            return HashMap::new();
        }
    };
    let air: HashMap<_, _> = (bodies.iter())
        .filter_map(|(guid, body)| {
            let air = AirDensity::read(assets, datacore.records(), &ecosystems, body);
            air.inspect_err(|e| tracing::warn!(body = body.short_id(), "no air: {e}"))
                .ok()?
                .map(|air| (*guid, air))
        })
        .collect();
    tracing::info!(
        bodies = air.len(),
        elapsed_ms = start.elapsed().as_millis(),
        "read the air of planets and moons"
    );
    air
}

impl ShipsIndex {
    /// Number of listed vehicles (a quick "is it cooked" check).
    pub fn len(&self) -> usize {
        self.listed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.listed.is_empty()
    }

    /// The listed vehicle with this record name.
    pub fn by_record_name(&self, name: &str) -> Option<(&Guid, &Vehicle)> {
        let entry = self.listed.iter().find(|e| e.record_name == name)?;
        self.vehicles.get(&entry.guid).map(|v| (&entry.guid, v))
    }
}
