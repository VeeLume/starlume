//! The ships a player can pick: every vehicle a player can own (base hulls,
//! editions, reward ships), named from the locale.

use serde::{Deserialize, Serialize};
use svc_data::ships::{Defense, Listing, RecordCollection};
use svc_data::{CookedData, LocaleKey};

/// One ship in the picker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShipRow {
    /// `EntityClassDefinition` GUID.
    pub guid: String,
    pub record_name: String,
    /// The locale's `vehicleName`, else the record name.
    pub name: String,
    /// The maker's name and code (`RSI`); `None` when the data has none.
    pub manufacturer: Option<String>,
    pub manufacturer_code: Option<String>,
    /// `vehicleCareer` / `vehicleRole`, resolved (`Transporter`,
    /// `Medium Freight / Gun Ship`).
    pub career: Option<String>,
    pub role: Option<String>,
    /// `crewSize`: CIG's crew figure.
    pub crew: i32,
    /// The stock loadout's seats by what they control.
    pub seats: crate::Seats,
    /// The ship this is an edition or reward version of, when it is one:
    /// another paint, name or set of changeable parts of it
    /// (sc-vehicles' `same_ship_as`). The picker lists it under that ship.
    /// Never a third ship's edition itself.
    pub base: Option<String>,
    /// A ground vehicle.
    pub ground: bool,
    /// A hover bike (gravlev): not a ground vehicle, listed with them.
    pub gravlev: bool,
    /// Handed out by a contract or reward terminal.
    pub reward: bool,
    /// Cargo grids of the stock loadout, SCU (sc-vehicles' `Storage`).
    pub cargo: Option<f64>,
    /// The stock armour's deflection per damage type: a hit at or below it
    /// does nothing (which guns can hurt this ship at all).
    #[serde(default)]
    pub deflection: Option<crate::view::Typed<f32>>,
}

impl ShipRow {
    /// The ways other lists spell the ship, for joining one that has no
    /// GUID for it (UEX's prices): the name, with its maker in front, the
    /// maker in place of the name's first word ("Grey's Shiv", "Grey's
    /// Market Shiv"), and without a leading maker code ("RSI Constellation
    /// Mk V Centaurus", "Constellation Mk V Centaurus").
    pub fn names(&self) -> Vec<String> {
        let name = self.name.trim();
        let mut out = vec![name.to_string()];
        if let Some(m) = &self.manufacturer {
            out.push(format!("{m} {name}"));
            if let Some((_, rest)) = name.split_once(' ') {
                out.push(format!("{m} {rest}"));
            }
        }
        if let Some(code) = &self.manufacturer_code
            && let Some(rest) = name.strip_prefix(code.as_str())
        {
            out.push(rest.trim().to_string());
        }
        out
    }
}

/// One ship's name as [`ships`] gives it, without building the list: the
/// locale's `vehicleName`, else the record name. `None` for a GUID that is
/// no vehicle.
pub fn ship_name(cooked: &CookedData, guid: &str) -> Option<String> {
    let guid: svc_data::Guid = guid.parse().ok()?;
    let index = &cooked.ships;
    let vehicle = index.vehicles.get(&guid)?;
    vehicle
        .name_key
        .as_ref()
        .and_then(|k| cooked.locale.resolve(k))
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .or_else(|| {
            index
                .listed
                .iter()
                .find(|e| e.guid == guid)
                .map(|e| e.record_name.clone())
        })
}

/// Every ship a player can own, sorted by name.
pub fn ships(cooked: &CookedData) -> Vec<ShipRow> {
    let index = &cooked.ships;
    let text = |k: Option<&LocaleKey>| {
        k.and_then(|k| cooked.locale.resolve(k))
            .filter(|n| !n.is_empty())
            .map(str::to_string)
    };
    let makers = cooked.holotable.manufacturers.as_ref();
    let mut rows: Vec<ShipRow> = index
        .listed
        .iter()
        .filter_map(|e| {
            let v = index.vehicles.get(&e.guid)?;
            let maker = v
                .manufacturer
                .as_ref()
                .and_then(|g| makers.and_then(|m| m.get(g)));
            Some(ShipRow {
                guid: e.guid.to_string(),
                record_name: e.record_name.clone(),
                name: text(v.name_key.as_ref()).unwrap_or_else(|| e.record_name.clone()),
                manufacturer: maker.and_then(|m| text(m.name_key.as_ref())),
                manufacturer_code: maker.map(|m| m.code.clone()).filter(|c| !c.is_empty()),
                career: text(v.career_key.as_ref()),
                role: text(v.role_key.as_ref()),
                crew: v.crew_size,
                seats: crate::seats(cooked, v, &v.stock),
                base: v
                    .same_ship_as
                    .filter(|b| index.listed.iter().any(|l| l.guid == *b))
                    .map(|b| b.to_string()),
                ground: v.ground,
                gravlev: v.gravlev,
                reward: v.listing == Listing::Reward,
                cargo: crate::view::storage(cooked, v, &e.guid, &v.stock).map(|s| s.cargo),
                // The armour alone: no power network needed.
                deflection: Defense::compute(v, &v.stock, &index.vehicles, &index.components)
                    .armor
                    .as_ref()
                    .and_then(|a| a.deflection.as_ref())
                    .map(crate::view::Typed::of),
            })
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name).then(a.record_name.cmp(&b.record_name)));
    rows
}
