//! Display names for the internal names the game writes into its log and
//! its telemetry stream: a place (`Stanton4_NewBabbage`), a vehicle class
//! (`RSI_Constellation_Mk5_Centaurus`), an item or resource GUID.
//!
//! Reference-catalog framework (CONTRIBUTING module rule 4): every lookup
//! here reads the cooked indices and the bundled locale, nothing else. A
//! name the cook does not know is `None`; the caller decides what to show
//! instead.
//!
//! **Places** are `StarMapObject` records, and the log names a place by its
//! record name. The cook's record paths give each location's record name,
//! so the join is exact (no guessing from the text).
//!
//! **Not here: shops.** The log names a shop by its entity in the level
//! (`SCShop_CousinCrows_Orison`); no cooked index maps that to the name on
//! the shop's sign. (The `Shop_*` manufacturer records look like the join
//! and are not: most carry a placeholder name.)

use std::collections::HashMap;
use std::str::FromStr;

use sc_holotable::asset::{Guid, RecordCollection};
use sc_holotable::locations::{Location, LocationKind};

use crate::cooked::CookedData;

/// A place with the places it lies in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceName {
    pub name: String,
    /// What it lies in, nearest first (`microTech`, `Stanton`).
    pub parents: Vec<String>,
}

/// What an area of the log is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AreaKind {
    Place(PlaceName),
    /// What places lie in (a planet, a system): being in one does not say
    /// at which place.
    Region,
}

/// A name the locale really has: not empty, not one of the game's
/// placeholder texts.
pub(crate) fn real(name: &str) -> Option<&str> {
    let name = name.trim();
    (!name.is_empty() && !name.contains("PLACEHOLDER") && !name.contains("UNINITIALIZED"))
        .then_some(name)
}

/// A record name without its type prefix, lower-cased
/// (`StarMapObject.Stanton4_NewBabbage` → `stanton4_newbabbage`).
fn record_key(name: &str) -> String {
    name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase()
}

/// The number the game's log gives an area one comes into: the CRC-32C of its
/// star map entry's GUID, taken as two little-endian halves.
pub fn area_id(guid: &Guid) -> u32 {
    let hex: Vec<u8> = (guid.to_string().bytes())
        .filter_map(|c| (c as char).to_digit(16))
        .map(|d| d as u8)
        .collect();
    let bytes: Vec<u8> = hex.chunks(2).map(|d| d[0] << 4 | d[1]).collect();
    let (first, second) = bytes.split_at(8);
    !(first.iter().rev().chain(second.iter().rev())).fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| {
            (c >> 1) ^ (0x82F6_3B78 & (c & 1).wrapping_neg())
        })
    })
}

/// The places of one cook by record name. Built per batch of lookups (one
/// walk over the locations), not kept: a session names a handful of places
/// a few times an hour.
pub struct PlaceNames<'a> {
    cooked: &'a CookedData,
    by_record: HashMap<String, &'a Location>,
}

impl<'a> PlaceNames<'a> {
    /// Every place's record name in small letters, and its record.
    pub(crate) fn records(&self) -> impl Iterator<Item = (&str, Guid)> {
        (self.by_record.iter()).map(|(name, location)| (name.as_str(), location.guid))
    }

    /// The record behind `internal`, named or not.
    pub fn guid(&self, internal: &str) -> Option<Guid> {
        Some(self.by_record.get(&internal.to_ascii_lowercase())?.guid)
    }

    /// The place the game calls `internal`, if the cook has it and the
    /// locale names it.
    pub fn get(&self, internal: &str) -> Option<PlaceName> {
        self.cooked
            .place_name(self.by_record.get(&internal.to_ascii_lowercase())?)
    }

    /// The planet or moon behind the name of its entity, as the log loads
    /// it: `pyro3` is the record name, `OOC_Stanton_3b_Wala` spells the
    /// record's (`Stanton3b`) in parts.
    pub fn body(&self, entity: &str) -> Option<PlaceName> {
        match entity.split('_').collect::<Vec<_>>()[..] {
            ["OOC", system, code, ..] => self.get(&format!("{system}{code}")),
            _ => self.get(entity),
        }
    }
}

/// Something places lie in, not a place itself: a body, a system, the space
/// around a Lagrange point.
fn is_region(kind: &LocationKind) -> bool {
    matches!(
        kind,
        LocationKind::Planet
            | LocationKind::Moon
            | LocationKind::S42Planet
            | LocationKind::S42Moon
            | LocationKind::Star
            | LocationKind::SolarSystem
            | LocationKind::LagrangePoint
    )
}

impl CookedData {
    fn place_name(&self, location: &Location) -> Option<PlaceName> {
        let locale = &self.locale;
        let name = real(location.display_name(locale)?)?;
        let parents = (self.holotable.locations.as_ref()?)
            .ancestors(&location.guid)
            .filter_map(|a| a.display_name(locale).and_then(real))
            .map(str::to_owned)
            .collect();
        Some(PlaceName {
            name: name.to_owned(),
            parents,
        })
    }

    /// What each of `areas` ([`area_id`]) is. One the game data does not
    /// have is left out.
    pub fn areas(&self, areas: &[u32]) -> HashMap<u32, AreaKind> {
        let Some(locations) = self
            .holotable
            .locations
            .as_ref()
            .filter(|_| !areas.is_empty())
        else {
            return HashMap::new();
        };
        (locations.iter())
            .map(|(guid, location)| (area_id(guid), location))
            .filter(|(area, _)| areas.contains(area))
            .filter_map(|(area, location)| {
                let kind = if is_region(&location.kind) {
                    AreaKind::Region
                } else {
                    AreaKind::Place(self.place_name(location)?)
                };
                Some((area, kind))
            })
            .collect()
    }

    /// The lookup for places by the game's internal name.
    pub fn place_names(&self) -> PlaceNames<'_> {
        let by_record = match (&self.holotable.locations, &self.holotable.paths) {
            (Some(locations), Some(paths)) => locations
                .iter()
                .filter_map(|(guid, location)| Some((record_key(&paths.get(guid)?.name), location)))
                .collect(),
            _ => HashMap::new(),
        };
        PlaceNames {
            cooked: self,
            by_record,
        }
    }

    /// A vehicle's name by its class (its record name), as the stream
    /// reports it. Every vehicle the cook has, not only the ones a player
    /// can own: a session also sits in mission ships.
    pub fn vehicle_name(&self, class_name: &str) -> Option<String> {
        let ships = &self.ships;
        let vehicle = match ships.by_record_name(class_name) {
            Some((_, vehicle)) => vehicle,
            None => {
                let wanted = class_name.to_ascii_lowercase();
                let paths = self.holotable.paths.as_ref()?;
                ships
                    .vehicles
                    .iter()
                    .find(|(guid, _)| {
                        paths
                            .get(guid)
                            .is_some_and(|p| record_key(&p.name) == wanted)
                    })?
                    .1
            }
        };
        let name = self.locale.resolve(vehicle.name_key.as_ref()?)?;
        real(name).map(str::to_owned)
    }

    /// An item's name by its record GUID.
    pub fn item_name(&self, guid: &str) -> Option<String> {
        let guid = Guid::from_str(guid).ok()?;
        let item = self.holotable.items.as_ref()?.get(&guid)?;
        item.display_name(&self.locale)
            .and_then(real)
            .map(str::to_owned)
    }

    /// Items' names by class (record name), for the lines that name an item
    /// that way and carry no GUID (`arma_barrel_supp_s2`). One walk over
    /// the record names for the whole batch; a class the cook does not
    /// have, or the locale does not name, is left out.
    pub fn item_names_by_class(&self, classes: &[String]) -> HashMap<String, String> {
        let (Some(items), Some(paths)) = (&self.holotable.items, &self.holotable.paths) else {
            return HashMap::new();
        };
        if classes.is_empty() {
            return HashMap::new();
        }
        let mut names = HashMap::new();
        for record in paths.iter() {
            let key = record.name.rsplit('.').next().unwrap_or(&record.name);
            let Some(class) = classes.iter().find(|c| c.eq_ignore_ascii_case(key)) else {
                continue;
            };
            // Other record types can share the name: only an item counts.
            if let Some(name) = items
                .get(&record.guid)
                .and_then(|item| item.display_name(&self.locale))
                .and_then(real)
            {
                names.insert(class.clone(), name.to_owned());
            }
        }
        names
    }

    /// A resource's (commodity's) name by its record GUID.
    pub fn resource_name(&self, guid: &str) -> Option<String> {
        let guid = Guid::from_str(guid).ok()?;
        let resource = self.holotable.resources.as_ref()?.get(&guid)?;
        self.locale
            .resolve(&resource.name_key)
            .and_then(real)
            .map(str::to_owned)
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

    fn location(n: u8, name_key: &str, parent: Option<u8>, kind: LocationKind) -> Location {
        Location {
            guid: guid(n),
            name_key: Some(LocaleKey::new(name_key)),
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
        }
    }

    fn path(n: u8, name: &str) -> RecordPath {
        RecordPath {
            guid: guid(n),
            name: name.to_owned(),
            struct_index: 0,
            is_main: true,
            path: format!("libs/foundry/records/starmap/{n}.xml"),
        }
    }

    /// Three made-up places: a landing zone on a planet in a system, and one
    /// the locale has only a placeholder for.
    fn cooked() -> CookedData {
        let locations = Locations::from_locations([
            location(1, "@sys_Vega", None, LocationKind::Star),
            location(2, "@planet_Aremis", Some(1), LocationKind::Planet),
            location(3, "@lz_NewCorvo", Some(2), LocationKind::LandingZone),
            location(4, "@lz_Unnamed", Some(2), LocationKind::LandingZone),
            location(5, "@moon_Brell", Some(2), LocationKind::Moon),
        ]);
        let mut paths = RecordPaths::new();
        paths.insert(path(1, "StarMapObject.Vega"));
        paths.insert(path(2, "StarMapObject.Vega2"));
        paths.insert(path(3, "StarMapObject.Vega2_NewCorvo"));
        paths.insert(path(4, "StarMapObject.Vega2_Unnamed"));
        paths.insert(path(5, "StarMapObject.Vega2b"));
        let mut locale = LocaleMap::new();
        locale.set("sys_Vega", "Vega");
        locale.set("planet_Aremis", "Aremis");
        locale.set("lz_NewCorvo", "New Corvo");
        locale.set("lz_Unnamed", "<= PLACEHOLDER =>");
        locale.set("moon_Brell", "Brell");
        CookedData {
            holotable: HolotableSnapshot {
                locations: Some(locations),
                paths: Some(paths),
                ..Default::default()
            },
            locale,
            ..Default::default()
        }
    }

    #[test]
    fn a_place_is_found_by_its_record_name_with_what_it_lies_in() {
        let cooked = cooked();
        let places = cooked.place_names();
        assert_eq!(
            places.get("Vega2_NewCorvo"),
            Some(PlaceName {
                name: "New Corvo".into(),
                parents: vec!["Aremis".into(), "Vega".into()],
            })
        );
        // The log's casing is not the record's.
        assert!(places.get("vega2_newcorvo").is_some());
    }

    #[test]
    fn a_body_is_found_by_the_name_of_its_entity() {
        let cooked = cooked();
        let places = cooked.place_names();
        let name = |entity: &str| places.body(entity).map(|p| p.name);
        assert_eq!(name("OOC_Vega_2b_Brell").as_deref(), Some("Brell"));
        assert_eq!(name("OOC_Vega_2_Aremis").as_deref(), Some("Aremis"));
        assert_eq!(name("vega2").as_deref(), Some("Aremis"));
        assert_eq!(name("OOC_Vega_9_Nowhere"), None);
    }

    #[test]
    fn an_area_is_a_place_or_what_places_lie_in() {
        let cooked = cooked();
        let areas = [1, 2, 3, 4, 5].map(|n| area_id(&guid(n)));
        let known = cooked.areas(&areas);
        let new_corvo = PlaceName {
            name: "New Corvo".into(),
            parents: vec!["Aremis".into(), "Vega".into()],
        };
        assert_eq!(known[&areas[2]], AreaKind::Place(new_corvo));
        for region in [areas[0], areas[1], areas[4]] {
            assert_eq!(known[&region], AreaKind::Region);
        }
        assert!(!known.contains_key(&areas[3]), "a placeholder is no name");
        assert!(cooked.areas(&[7]).is_empty());
    }

    #[test]
    fn an_unknown_or_unnamed_place_is_none() {
        let cooked = cooked();
        let places = cooked.place_names();
        assert_eq!(places.get("Vega3_Nowhere"), None);
        assert_eq!(
            places.get("Vega2_Unnamed"),
            None,
            "a placeholder is no name"
        );
        assert_eq!(
            CookedData::default().place_names().get("Vega2_NewCorvo"),
            None
        );
    }

    #[test]
    fn items_are_found_by_class_when_a_line_has_no_guid() {
        use sc_holotable::asset::generated::{EItemSubType, EItemType};
        use sc_holotable::items::{Item, Items};

        let item = |name_key: &str| Item {
            name_key: Some(LocaleKey::new(name_key)),
            short_name_key: None,
            desc_key: None,
            item_type: EItemType::from_dcb_str("WeaponAttachment"),
            item_sub_type: EItemSubType::from_dcb_str("UNDEFINED"),
            size: 2,
            grade: 1,
            tags: vec![],
            required_tags: vec![],
            mass: None,
            inventory: None,
            occupancy: Default::default(),
            resource_container: None,
        };
        let mut items = Items::new();
        items.insert(guid(1), item("@item_NameScope"));
        items.insert(guid(2), item("@item_NameUnnamed"));
        let mut paths = RecordPaths::new();
        paths.insert(path(1, "EntityClassDefinition.tnkr_optics_x4_s2"));
        paths.insert(path(2, "EntityClassDefinition.tnkr_barrel_supp_s2"));
        // A record of another type with an asked-for name is no item.
        paths.insert(path(3, "SomethingElse.tnkr_ubarrel_lasr_s1"));
        let mut locale = LocaleMap::new();
        locale.set("item_NameScope", "Tinker 4x Scope");
        locale.set("item_NameUnnamed", "<= PLACEHOLDER =>");
        let cooked = CookedData {
            holotable: HolotableSnapshot {
                items: Some(items),
                paths: Some(paths),
                ..Default::default()
            },
            locale,
            ..Default::default()
        };

        let asked = [
            // The log's casing is not the record's.
            "TNKR_optics_x4_s2".to_owned(),
            "tnkr_barrel_supp_s2".to_owned(),
            "tnkr_ubarrel_lasr_s1".to_owned(),
            "tnkr_never_cooked".to_owned(),
        ];
        let names = cooked.item_names_by_class(&asked);
        assert_eq!(names.len(), 1, "{names:?}");
        assert_eq!(names["TNKR_optics_x4_s2"], "Tinker 4x Scope");
        assert!(CookedData::default().item_names_by_class(&asked).is_empty());
    }

    #[test]
    fn nothing_cooked_names_nothing() {
        let empty = CookedData::default();
        assert_eq!(empty.vehicle_name("VEGA_Courier"), None);
        assert_eq!(
            empty.item_name("5e6f7a8b-aaaa-4bbb-8ccc-ddddeeeeffff"),
            None
        );
        assert_eq!(empty.resource_name("not a guid"), None);
    }

    #[test]
    fn the_logs_number_of_an_area() {
        let levski = "468d4102-a210-47b5-8bc3-084f791a173c".parse().unwrap();
        assert_eq!(area_id(&levski), 3_723_364_946);
        let gateway = "a66119fa-6d93-4e56-bcd1-c9bd2c50beb7".parse().unwrap();
        assert_eq!(area_id(&gateway), 3_978_634_644);
    }
}
