//! The star map off the cook: sc-holotable's travel data and location names
//! handed to [`svc_maps::StarIndex`], which sorts them. Made on demand in
//! some milliseconds, so nothing of it is saved.

use std::collections::HashMap;

use sc_holotable::asset::{Guid, RecordCollection};
use sc_holotable::locations::{Body, Location, LocationKind};
use svc_maps::{RawBody, RawKind, RawPlace, StarIndex};

use crate::cooked::CookedData;
use crate::names::{area_id, real};

fn kind_of(kind: &LocationKind) -> RawKind {
    match kind {
        LocationKind::JumpPoint | LocationKind::ManmadeJumpPoint => RawKind::JumpPoint,
        LocationKind::LandingZone => RawKind::LandingZone,
        LocationKind::Manmade | LocationKind::ManmadeVisibleOnInteraction => RawKind::Manmade,
        LocationKind::Asteroid | LocationKind::AsteroidValidQt => RawKind::Asteroid,
        LocationKind::Outpost | LocationKind::OutpostOnInteraction => RawKind::Outpost,
        LocationKind::LagrangePoint => RawKind::LagrangePoint,
        _ => RawKind::Other,
    }
}

impl CookedData {
    /// Every body and place of every system.
    pub fn star_map(&self) -> StarIndex {
        let Some(locations) = self.holotable.locations.as_ref() else {
            return StarIndex::default();
        };
        let name = |l: &Location| {
            l.display_name(&self.locale)
                .and_then(real)
                .map(str::to_owned)
        };
        let named = |g: Option<Guid>| locations.get(&g?).and_then(name);
        let travel = &self.ships.travel;
        let bodies = travel
            .bodies()
            .iter()
            .filter_map(|(_, b)| {
                Some(RawBody {
                    guid: b.guid.to_string(),
                    name: named(Some(b.guid))?,
                    code: b.short_id().to_owned(),
                    system: named(b.system)?,
                    position: b.position,
                    radius: b.radius,
                    air: b.atmosphere_height.is_some_and(|h| h > 0.0),
                    day: b.rotation_period_h,
                })
            })
            .collect();
        let places = travel
            .waypoints()
            .iter()
            .filter_map(|(_, w)| {
                Some(RawPlace {
                    guid: w.guid.to_string(),
                    name: w.display_name(&self.locale).and_then(real)?.to_owned(),
                    kind: kind_of(&w.kind),
                    system: named(w.system)?,
                    position: w.position,
                    anchor: w.anchor.map(|g| g.to_string()),
                    local: w.local,
                })
            })
            .collect();
        let links: Vec<[String; 2]> = travel
            .links()
            .iter()
            .map(|(_, l)| [l.entry.to_string(), l.exit.to_string()])
            .collect();
        let mut map = StarIndex::sort(bodies, places, &links);
        for refinery in self.refining.places() {
            if let Some(id) = self.star_place(&map, &refinery.to_string()) {
                map.set_refinery(&id);
            }
        }
        map
    }

    /// The planet or moon behind a [`StarBody::id`](svc_maps::StarBody::id).
    pub fn star_body(&self, id: &str) -> Option<&Body> {
        self.ships.travel.bodies().get(&id.parse().ok()?)
    }

    /// How dense its air is by height; `None` without air.
    pub fn star_air(&self, id: &str) -> Option<crate::ships::AirDensity> {
        self.ships.air.get(&id.parse().ok()?).copied()
    }

    /// The place on the map an entry of the star map is, or lies in: a
    /// hangar's is the station it belongs to.
    pub fn star_place(&self, map: &StarIndex, guid: &str) -> Option<String> {
        if let Some(id) = map.id(guid) {
            return Some(id.to_owned());
        }
        let parsed: Guid = guid.parse().ok()?;
        self.holotable
            .locations
            .as_ref()?
            .ancestors(&parsed)
            .find_map(|l| map.id(&l.guid.to_string()).map(str::to_owned))
    }

    /// How far from a place of the map quantum travel to it ends, m.
    pub fn star_arrival(&self, place: &str) -> Option<f64> {
        let locations = self.holotable.locations.as_ref()?;
        let quantum = locations.get(&place.parse().ok()?)?.quantum?;
        Some(f64::from(quantum.arrival_radius)).filter(|m| *m > 0.0)
    }

    /// What the map calls every place the game's telemetry can name, by that
    /// name (`Pyro2_Outpost_col_m_scrp_indy_001`) in small letters.
    pub fn star_names(&self, map: &StarIndex) -> HashMap<String, String> {
        (self.place_names().records())
            .filter_map(|(name, guid)| {
                Some((name.to_owned(), self.star_place(map, &guid.to_string())?))
            })
            .collect()
    }

    /// What the map calls every area the game's log can name
    /// ([`crate::names::area_id`]): its place, or the body it is on.
    pub fn star_areas(&self, map: &StarIndex) -> HashMap<u32, String> {
        let Some(locations) = &self.holotable.locations else {
            return HashMap::new();
        };
        (locations.iter())
            .filter_map(|(guid, _)| Some((area_id(guid), self.star_place(map, &guid.to_string())?)))
            .collect()
    }
}
