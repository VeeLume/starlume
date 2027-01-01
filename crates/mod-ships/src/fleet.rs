//! Every ship's fighting and flying figures with its stock loadout: what
//! the ship list, the ratings and the targets page compare ships by.
//!
//! Each ship's figures are [`view`]'s for its stock loadout in SCM, with the
//! power the ship shares out by itself. Nothing is rated here: what a figure
//! is worth among the others is the page's to say.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use svc_data::{CookedData, Guid, Recipes};

use crate::candidates::weapon_entries;
use crate::power::PowerInput;
use crate::tree::{Slot, System};
use crate::view::{LoadoutInput, ShipView, Typed, view};

/// Guns of one kind on a ship.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetGun {
    pub item: String,
    pub name: String,
    pub size: i32,
    pub count: u32,
    /// They sit in a turret, crewed or remote: not the pilot's.
    pub turret: bool,
    /// One shot's damage.
    pub shot: Typed<f32>,
    /// All of them together, damage per second: firing, over a long fight,
    /// and over the first [`crate::view::WINDOW`] seconds of one.
    pub burst: f32,
    pub sustained: f32,
    pub window: f32,
}

/// One ship's figures with its stock loadout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetShip {
    pub guid: String,
    pub guns: Vec<FleetGun>,
    pub missiles: u32,
    /// The largest shield generator its ports take; `None` without one the
    /// data lists.
    pub shield_size: Option<i32>,
    pub shield_health: f32,
    /// HP/s at the power the ship gives its shields.
    pub shield_regen: f32,
    /// The share of a hit the shields cancel at that power, and the share of
    /// the rest a full face takes.
    pub shield_resistance: Option<Typed<f32>>,
    pub shield_absorption: Option<Typed<f32>>,
    pub armor_health: f32,
    /// A hit at or below it does nothing while the armour is whole.
    pub deflection: Option<Typed<f32>>,
    /// Damage the hull, and the armour itself, take per point.
    pub hull_damage: Option<Typed<f32>>,
    pub durability: Option<Typed<f32>>,
    /// Every part's HP together, and what must go to destroy the ship.
    pub hull_health: f32,
    pub vital_health: f32,
    /// m/s: in combat, with boost, and the most it does.
    pub scm_speed: Option<f32>,
    pub boost_speed: Option<f32>,
    pub nav_speed: Option<f32>,
    /// Seconds for a jump of 32 Gm, spool-up included, and how far a full
    /// quantum tank goes, Gm.
    pub jump_32gm: Option<f64>,
    pub quantum_range: Option<f64>,
    /// Width, length, height, m.
    pub dimensions: Option<[f32; 3]>,
    pub em: f64,
    pub ir: f64,
}

/// The figures of every ship of the build. Works out each ship's whole page,
/// so it takes all the machine's cores a moment: call it off the async
/// runtime, once per build.
pub fn fleet(cooked: &CookedData) -> Vec<FleetShip> {
    let listed = &cooked.ships.listed;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = listed.len().div_ceil(cores).max(1);
    std::thread::scope(|s| {
        let parts: Vec<_> = listed
            .chunks(share)
            .map(|ships| {
                s.spawn(move || {
                    let weapons = weapon_entries(cooked);
                    ships
                        .iter()
                        .filter_map(|e| ship(cooked, &weapons, &e.guid))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

fn ship(
    cooked: &CookedData,
    weapons: &HashMap<&str, &svc_data::ShipWeaponEntry>,
    guid: &Guid,
) -> Option<FleetShip> {
    let input = LoadoutInput {
        ship: guid.to_string(),
        edits: Vec::new(),
    };
    let v = view(cooked, &Recipes::default(), &input, &PowerInput::default()).ok()?;
    let shield = v.summary.shield.as_ref();
    let armor = v.summary.armor.as_ref();
    let flight = v.summary.flight.as_ref();
    let quantum = v.summary.quantum.as_ref();
    Some(FleetShip {
        guns: guns(weapons, &v),
        missiles: v.summary.missiles.as_ref().map_or(0, |m| m.count as u32),
        shield_size: shield_size(&v.slots),
        shield_health: v.summary.shield_health.unwrap_or_default(),
        shield_regen: v
            .power
            .as_ref()
            .map(|p| p.shield_regen as f32)
            .or(v.summary.shield_regen_max)
            .unwrap_or_default(),
        shield_resistance: shield.and_then(|s| Some(at(s.resistance?, s.ratio))),
        shield_absorption: shield.and_then(|s| Some(at(s.absorption?, 1.0))),
        armor_health: armor.and_then(|a| a.health).unwrap_or_default(),
        deflection: armor.and_then(|a| a.deflection),
        hull_damage: armor.and_then(|a| a.hull_damage),
        durability: armor.and_then(|a| a.durability),
        hull_health: v.summary.hull_health,
        vital_health: v
            .summary
            .hull
            .parts
            .iter()
            .filter(|p| p.vital)
            .map(|p| p.hp)
            .sum(),
        scm_speed: flight.map(|f| f.scm_speed),
        boost_speed: flight.map(|f| f.boost_speed_forward),
        nav_speed: flight.map(|f| f.max_speed),
        jump_32gm: quantum.and_then(|q| q.times.get(64).map(|t| t.1)),
        quantum_range: quantum.and_then(|q| q.range_gm),
        dimensions: v.summary.hull.dimensions,
        em: v.power.as_ref().map_or(0.0, |p| p.em),
        ir: v.power.as_ref().map_or(0.0, |p| p.ir),
        guid: v.ship,
    })
}

/// A range's value at `share` of the way.
fn at(range: Typed<[f32; 2]>, share: f32) -> Typed<f32> {
    let f = |[min, max]: [f32; 2]| min + (max - min) * share;
    Typed {
        physical: f(range.physical),
        energy: f(range.energy),
        distortion: f(range.distortion),
    }
}

/// The ship's guns, alike ones together, the pilot's first.
fn guns(weapons: &HashMap<&str, &svc_data::ShipWeaponEntry>, v: &ShipView) -> Vec<FleetGun> {
    let mut out: Vec<FleetGun> = Vec::new();
    for g in &v.guns {
        let Some((slot, turret)) = find(&v.slots, &g.path, false) else {
            continue;
        };
        let Some(item) = slot.item.as_deref() else {
            continue;
        };
        let shot = weapons
            .get(item)
            .and_then(|w| w.damage)
            .map(|d| Typed {
                physical: d.physical,
                energy: d.energy,
                distortion: d.distortion,
            })
            .unwrap_or_default();
        let (burst, sustained, window) = (
            g.burst.unwrap_or_default(),
            g.sustained.unwrap_or_default(),
            g.window.unwrap_or_default(),
        );
        match out
            .iter_mut()
            .find(|o| o.item == item && o.turret == turret)
        {
            Some(o) => {
                o.count += 1;
                o.burst += burst;
                o.sustained += sustained;
                o.window += window;
            }
            None => out.push(FleetGun {
                item: item.to_string(),
                name: slot.name.clone().unwrap_or_default(),
                size: slot.size,
                count: 1,
                turret,
                shot,
                burst,
                sustained,
                window,
            }),
        }
    }
    out.sort_by_key(|g| g.turret);
    out
}

/// The slot at `path` (`/`-joined), and whether it is part of a turret.
fn find<'a>(slots: &'a [Slot], path: &str, turret: bool) -> Option<(&'a Slot, bool)> {
    slots.iter().find_map(|s| {
        let turret = turret || s.system == System::Turrets;
        let here = s.path.join("/");
        if here == path {
            return Some((s, turret));
        }
        path.starts_with(&format!("{here}/"))
            .then(|| find(&s.children, path, turret))?
    })
}

fn shield_size(slots: &[Slot]) -> Option<i32> {
    slots
        .iter()
        .flat_map(|s| {
            let own = (s.item_type.as_deref() == Some("Shield")).then_some(s.max_size);
            own.into_iter().chain(shield_size(&s.children))
        })
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(path: &[&str], system: System, children: Vec<Slot>) -> Slot {
        Slot {
            path: path.iter().map(|p| p.to_string()).collect(),
            label: None,
            min_size: 1,
            max_size: 3,
            editable: true,
            item: Some(path.join("-")),
            name: None,
            item_type: None,
            sub_type: None,
            size: 3,
            grade: 1,
            class: None,
            system,
            stats: Vec::new(),
            blueprint: None,
            crafted: None,
            children,
        }
    }

    #[test]
    fn a_gun_in_a_turret_is_not_the_pilots() {
        let slots = [
            slot(
                &["nose"],
                System::Weapons,
                vec![slot(&["nose", "gun"], System::Weapons, Vec::new())],
            ),
            slot(
                &["nose_top"],
                System::Turrets,
                vec![slot(&["nose_top", "gun"], System::Weapons, Vec::new())],
            ),
        ];
        assert!(!find(&slots, "nose/gun", false).unwrap().1);
        assert!(find(&slots, "nose_top/gun", false).unwrap().1);
        assert!(find(&slots, "nose_top/none", false).is_none());
    }

    #[test]
    fn a_ships_class_goes_by_its_largest_shield() {
        let mut small = slot(&["a"], System::Shields, Vec::new());
        small.item_type = Some("Shield".into());
        small.max_size = 1;
        let mut large = small.clone();
        large.max_size = 2;
        let mount = slot(&["b"], System::Other, vec![large]);
        assert_eq!(shield_size(&[small, mount]), Some(2));
        assert_eq!(shield_size(&[slot(&["c"], System::Fuel, Vec::new())]), None);
    }

    #[test]
    fn resistance_follows_the_power() {
        let r = Typed {
            physical: [0.0, 0.5],
            energy: [0.2, 0.4],
            distortion: [0.0, 0.0],
        };
        assert_eq!(at(r, 0.5).physical, 0.25);
        assert!((at(r, 1.0).energy - 0.4).abs() < 1e-6);
    }
}
