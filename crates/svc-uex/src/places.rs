//! What one can get done at a place: its services by UEX's own lists of
//! stations, cities and outposts, and its shops by what they sell. The names
//! are UEX's; whoever asks finds the places by them.

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;

use crate::feeds::{ItemPrice, Site, Terminal};

/// Something one goes to a place for, in the order it is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Service {
    Refuel,
    Repair,
    Clinic,
    Refinery,
    /// Cargo is moved by elevator or at a loading dock.
    Cargo,
    /// A commodity terminal.
    Trade,
    BuyShips,
    RentShips,
    ShipParts,
    ShipWeapons,
    /// Mining heads, modules and gadgets, salvage heads.
    MiningGear,
    Weapons,
    Armor,
    Clothing,
    Medicine,
    Food,
}

/// The lists a place is put together from.
#[derive(Debug, Clone, Default)]
pub struct PlaceLists {
    pub stations: Vec<Site>,
    pub cities: Vec<Site>,
    pub outposts: Vec<Site>,
    pub terminals: Vec<Terminal>,
    pub item_prices: Vec<ItemPrice>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shop {
    /// "Platinum Bay"; two of a name at one place are one.
    pub name: String,
    /// What it is worth going there for; never empty.
    pub sells: Vec<Service>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// What UEX calls it, the full name first.
    pub names: Vec<String>,
    pub system: String,
    /// The landing pads it has, small to large ("S" to "XL"); empty when
    /// UEX does not say.
    pub pads: Vec<String>,
    /// Everything there is, the shops' kinds included.
    pub services: Vec<Service>,
    pub shops: Vec<Shop>,
}

/// The kind of shop that sells goods of UEX's item category (`categories`,
/// read 2026-12-26). `None`: nothing one looks for a shop by.
fn sold_as(category: u32) -> Option<Service> {
    Some(match category {
        1..=5 | 7 | 24 => Service::Armor,
        8..=15 | 68 | 72 => Service::Clothing,
        16 => Service::Medicine,
        17 | 18 => Service::Weapons,
        19 | 21..=23 | 26 | 27 | 74 | 81..=84 | 86 | 103 => Service::ShipParts,
        28..=31 | 110 => Service::MiningGear,
        32..=35 | 70 | 79 | 80 | 90 => Service::ShipWeapons,
        62 | 63 => Service::Food,
        _ => return None,
    })
}

/// What a shop is there for. Most sell a bit of everything (a pharmacy has a
/// multi-tool, an armor shop drinks), so a kind counts when it is half of
/// the goods, or at least [`SOME`] of them and a tenth.
fn sells(goods: &[u32]) -> BTreeSet<Service> {
    const SOME: usize = 10;
    let mut of: HashMap<Service, usize> = HashMap::new();
    for kind in goods.iter().filter_map(|c| sold_as(*c)) {
        *of.entry(kind).or_default() += 1;
    }
    of.into_iter()
        .filter(|&(_, n)| n * 2 >= goods.len() || (n >= SOME && n * 10 >= goods.len()))
        .map(|(kind, _)| kind)
        .collect()
}

fn services(site: &Site) -> impl Iterator<Item = Service> {
    [
        (site.has_refuel, Service::Refuel),
        (site.has_repair, Service::Repair),
        (site.has_clinic, Service::Clinic),
        (site.has_refinery, Service::Refinery),
        (
            site.has_cargo_center | site.has_loading_dock | site.has_freight_elevator,
            Service::Cargo,
        ),
        (site.has_trade_terminal, Service::Trade),
    ]
    .into_iter()
    .filter(|(has, _)| *has != 0)
    .map(|(_, service)| service)
}

/// Every place the live servers have that has anything to go there for.
pub fn places(lists: &PlaceLists) -> Vec<Place> {
    let mut goods: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in lists.item_prices.iter().filter(|p| p.price_buy > 0.0) {
        goods.entry(p.id_terminal).or_default().push(p.id_category);
    }
    // The place a terminal is at, by list and id there. One at a station
    // names its planet's city as well, so the station goes first.
    let mut shops_at: HashMap<(usize, u32), Vec<Shop>> = HashMap::new();
    for t in lists.terminals.iter().filter(|t| t.is_available_live != 0) {
        let Some(at) = [t.id_space_station, t.id_city, t.id_outpost]
            .into_iter()
            .enumerate()
            .find(|(_, id)| *id != 0)
        else {
            continue;
        };
        let sells = match t.kind.as_str() {
            "item" => goods.get(&t.id).map(|g| sells(g)).unwrap_or_default(),
            "vehicle_buy" => [Service::BuyShips].into(),
            "vehicle_rent" => [Service::RentShips].into(),
            "commodity" => [Service::Trade].into(),
            _ => BTreeSet::new(),
        };
        if sells.is_empty() {
            continue;
        }
        let name = t.name.split(" - ").next().unwrap_or(&t.name).trim();
        let shops = shops_at.entry(at).or_default();
        match shops.iter_mut().find(|s| s.name == name) {
            Some(shop) => {
                let all: BTreeSet<Service> = shop.sells.iter().copied().chain(sells).collect();
                shop.sells = all.into_iter().collect();
            }
            None => shops.push(Shop {
                name: name.to_owned(),
                sells: sells.into_iter().collect(),
            }),
        }
    }
    let mut out = Vec::new();
    for (list, sites) in [&lists.stations, &lists.cities, &lists.outposts]
        .into_iter()
        .enumerate()
    {
        for site in sites {
            if site.is_available_live == 0 || site.is_decommissioned != 0 {
                continue;
            }
            let mut shops = shops_at.remove(&(list, site.id)).unwrap_or_default();
            let sold: Vec<Service> = shops.iter().flat_map(|s| s.sells.clone()).collect();
            // An outpost's only terminal goes by the outpost's own name.
            shops.retain(|s| s.name != site.name && Some(&s.name) != site.nickname.as_ref());
            shops.sort_by(|a, b| a.sells.cmp(&b.sells).then_with(|| a.name.cmp(&b.name)));
            let all: BTreeSet<Service> = services(site).chain(sold).collect();
            let pads = site.pad_types.as_deref().unwrap_or_default();
            if all.is_empty() {
                continue;
            }
            let mut names = vec![site.name.clone()];
            names.extend(site.nickname.clone().filter(|n| *n != site.name));
            out.push(Place {
                names,
                system: site.star_system_name.clone().unwrap_or_default(),
                pads: ["XS", "S", "M", "L", "XL"]
                    .into_iter()
                    .filter(|size| pads.split(',').any(|p| p.trim() == *size))
                    .map(str::to_owned)
                    .collect(),
                services: all.into_iter().collect(),
                shops,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(id: u32, name: &str) -> Site {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "star_system_name": "Stanton",
        }))
        .unwrap()
    }
    fn terminal(id: u32, kind: &str, name: &str) -> Terminal {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": name, "type": kind, "id_space_station": 7, "id_city": 3,
        }))
        .unwrap()
    }
    fn goods(terminal: u32, category: u32, n: usize) -> Vec<ItemPrice> {
        let row = serde_json::json!({
            "id_item": 1, "id_terminal": terminal, "id_category": category, "price_buy": 5,
        });
        vec![serde_json::from_value(row).unwrap(); n]
    }

    #[test]
    fn a_shop_is_there_for_what_it_mostly_sells() {
        let kinds = |rows: &[(u32, usize)]| -> Vec<Service> {
            let goods: Vec<u32> = rows
                .iter()
                .flat_map(|&(c, n)| std::iter::repeat_n(c, n))
                .collect();
            sells(&goods).into_iter().collect()
        };
        // A pharmacy: pens, a few tools, a container.
        assert_eq!(kinds(&[(16, 7), (18, 4), (65, 1)]), [Service::Medicine]);
        // An armor shop with a rack of guns, some pens and a drink.
        assert_eq!(
            kinds(&[(5, 177), (18, 68), (16, 3), (62, 1)]),
            [Service::Weapons, Service::Armor]
        );
        // Ten tools among two hundred ship parts.
        assert_eq!(kinds(&[(21, 200), (18, 10)]), [Service::ShipParts]);
        assert!(kinds(&[]).is_empty());
    }

    #[test]
    fn a_place_has_its_services_and_its_shops() {
        let mut station = site(7, "Everus Harbor");
        station.nickname = Some("Everus".into());
        station.has_clinic = 1;
        station.has_loading_dock = 1;
        station.pad_types = Some("L,S,M".into());
        let mut gone = site(8, "Gone");
        gone.is_available_live = 0;
        gone.has_clinic = 1;
        let lists = PlaceLists {
            stations: vec![station, gone, site(9, "Nothing there")],
            // The city below the station has the id its terminals name too.
            cities: vec![site(3, "Lorville")],
            outposts: vec![site(5, "HDMS-Edmond")],
            terminals: vec![
                Terminal {
                    id_space_station: 0,
                    id_city: 0,
                    id_outpost: 5,
                    ..terminal(6, "commodity", "HDMS-Edmond")
                },
                terminal(1, "item", "Platinum Bay - Everus Harbor"),
                terminal(2, "vehicle_rent", "Traveler Rentals - Everus Harbor"),
                terminal(3, "fuel", "Landing Services - Everus Harbor"),
                terminal(4, "item", "Never reported - Everus Harbor"),
                terminal(5, "item", "Platinum Bay - Upper deck - Everus Harbor"),
            ],
            item_prices: [goods(1, 21, 3), goods(5, 32, 3)].concat(),
            ..PlaceLists::default()
        };
        let all = places(&lists);
        assert_eq!(all.len(), 2);
        // Its terminal is the outpost itself and no shop to name.
        assert_eq!(all[1].services, [Service::Trade]);
        assert!(all[1].shops.is_empty());
        let p = &all[0];
        assert_eq!(p.names, ["Everus Harbor", "Everus"]);
        assert_eq!(p.pads, ["S", "M", "L"]);
        assert_eq!(
            p.services,
            [
                Service::Clinic,
                Service::Cargo,
                Service::RentShips,
                Service::ShipParts,
                Service::ShipWeapons
            ]
        );
        let shops: Vec<_> = p.shops.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(shops, ["Traveler Rentals", "Platinum Bay"]);
        assert_eq!(p.shops[1].sells, [Service::ShipParts, Service::ShipWeapons]);
    }
}
