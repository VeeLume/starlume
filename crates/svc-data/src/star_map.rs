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

/// Where on the star map something of the game's is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarSpot {
    pub system: String,
    /// The place, or else the body it is at. `None`: open space.
    pub place: Option<String>,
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

    /// Where an entry of the star map is: its place or body, else the system
    /// alone. The game has two entries for that, the star (`PyroStar`) and
    /// all of the system (`PyroSolarSystem`), which the log names in open
    /// space; the map calls a system by its star.
    pub fn star_spot(&self, map: &StarIndex, guid: &Guid) -> Option<StarSpot> {
        if let Some(place) = self.star_place(map, &guid.to_string()) {
            return Some(StarSpot {
                system: map.system_of(&place)?.to_owned(),
                place: Some(place),
            });
        }
        let locations = self.holotable.locations.as_ref()?;
        let root = std::iter::once(locations.get(guid)?)
            .chain(locations.ancestors(guid))
            .find(|l| matches!(l.kind, LocationKind::Star | LocationKind::SolarSystem))?;
        let star = if root.kind == LocationKind::Star {
            root
        } else {
            let names = self.place_names();
            let (name, _) = names.records().find(|(_, g)| *g == root.guid)?;
            let star = format!("{}star", name.strip_suffix("solarsystem")?);
            locations.get(&names.guid(&star)?)?
        };
        let system = star.display_name(&self.locale).and_then(real)?;
        (map.map.systems.iter().any(|s| s.name == system)).then(|| StarSpot {
            system: system.to_owned(),
            place: None,
        })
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
        (self.areas().into_iter())
            .filter_map(|(area, guid)| Some((area, self.star_place(map, &guid.to_string())?)))
            .collect()
    }

    /// Every area the game's log can name, by its number.
    pub fn areas(&self) -> HashMap<u32, Guid> {
        (self.holotable.locations.iter())
            .flat_map(|locations| locations.iter())
            .map(|(guid, _)| (area_id(guid), *guid))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_holotable::HolotableSnapshot;
    use sc_holotable::asset::generated::{ERespawnLocationType, NavPointIconEnum};
    use sc_holotable::asset::{LocaleKey, LocaleMap, RecordPath, RecordPaths};
    use sc_holotable::locations::Locations;

    fn guid(n: u8) -> Guid {
        Guid::from_bytes([n; 16])
    }

    #[test]
    fn an_area_is_a_place_a_body_or_open_space() {
        // Every name below is made up, in the shape the game writes them.
        let entries = [
            (1, "VegaStar", "Vega", None, LocationKind::Star),
            (2, "Vega2", "Aremis", Some(1), LocationKind::Planet),
            (
                3,
                "Vega2_NewCorvo",
                "New Corvo",
                Some(2),
                LocationKind::LandingZone,
            ),
            (
                4,
                "Vega2_NewCorvo_Clinic",
                "Clinic",
                Some(3),
                LocationKind::PointOfInterest,
            ),
            (
                5,
                "VegaSolarSystem",
                "Vega System",
                None,
                LocationKind::SolarSystem,
            ),
            (6, "TarnStar", "Tarn", None, LocationKind::Star),
            (7, "Beacon", "Beacon", None, LocationKind::Manmade),
        ];
        let mut paths = RecordPaths::new();
        let mut locale = LocaleMap::new();
        let mut locations = Vec::new();
        for (n, record, name, parent, kind) in entries {
            paths.insert(RecordPath {
                guid: guid(n),
                name: format!("StarMapObject.{record}"),
                struct_index: 0,
                is_main: true,
                path: format!("libs/foundry/records/starmap/{n}.xml"),
            });
            locale.set(record, name);
            locations.push(Location {
                guid: guid(n),
                name_key: Some(LocaleKey::new(format!("@{record}"))),
                desc_key: None,
                callouts: Vec::new(),
                kind,
                nav_icon: NavPointIconEnum::Default,
                respawn: ERespawnLocationType::None,
                parent: parent.map(guid),
                jurisdiction: None,
                quantum: None,
                amenities: Vec::new(),
                star_map_material: None,
            });
        }
        let cooked = CookedData {
            holotable: HolotableSnapshot {
                locations: Some(Locations::from_locations(locations)),
                paths: Some(paths),
                ..Default::default()
            },
            locale,
            ..Default::default()
        };
        let body = RawBody {
            guid: guid(2).to_string(),
            name: "Aremis".into(),
            code: "vega2".into(),
            system: "Vega".into(),
            position: [1e10, 0.0, 0.0],
            radius: 1e6,
            air: false,
            day: 0.0,
        };
        let place = RawPlace {
            guid: guid(3).to_string(),
            name: "New Corvo".into(),
            kind: RawKind::LandingZone,
            system: "Vega".into(),
            position: [1e10, 1e6, 0.0],
            anchor: None,
            local: None,
        };
        let map = StarIndex::sort(vec![body], vec![place], &[]);

        let spot = |n: u8| cooked.star_spot(&map, &guid(n));
        let at = |place: Option<u8>| {
            Some(StarSpot {
                system: "Vega".into(),
                place: place.map(|n| guid(n).to_string()),
            })
        };
        assert_eq!(spot(3), at(Some(3)));
        assert_eq!(spot(4), at(Some(3)), "a clinic is of its town");
        assert_eq!(spot(2), at(Some(2)));
        assert_eq!(spot(1), at(None));
        assert_eq!(spot(5), at(None), "the system is its star's");
        assert_eq!(spot(6), None, "a system the map does not have");
        assert_eq!(spot(7), None);
        assert_eq!(cooked.areas()[&area_id(&guid(3))], guid(3));
    }
}
