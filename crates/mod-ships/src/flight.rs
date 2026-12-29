//! What a flight computer asks of a ship by the class name the game's
//! telemetry gives it.

use svc_data::ships::{Flight, Mounted, Quantum};
use svc_data::{CookedData, RecordCollection};

/// How the ship flies, with its stock parts and no cargo: the telemetry tells
/// neither. `None` for one this build has none of.
pub fn flight(cooked: &CookedData, class: &str) -> Option<Flight> {
    let index = &cooked.ships;
    let (guid, vehicle) = index.by_record_name(class)?;
    let frames = index.frames.get(guid)?;
    Flight::compute(
        vehicle,
        &vehicle.stock,
        &index.vehicles,
        cooked.holotable.items.as_ref()?,
        &index.components,
        frames,
    )
}

/// How far a full quantum tank takes the ship with the drive it is sold
/// with, Gm. `None` for one without a drive, or not of this build.
pub fn quantum_range(cooked: &CookedData, class: &str) -> Option<f64> {
    Some(quantum(cooked, class)?.range() / 1e9).filter(|gm| gm.is_finite() && *gm > 0.0)
}

/// What that drive burns per Gm, in millionths of an SCU, as the game's log
/// counts it.
pub fn quantum_burns(cooked: &CookedData, class: &str) -> Option<f64> {
    burns(&quantum(cooked, class)?)
}

fn burns(drive: &Quantum) -> Option<f64> {
    Some(drive.fuel(1e9) * 1e6).filter(|burns| *burns > 0.0)
}

/// A quantum drive that can be fitted.
#[derive(Debug, Clone)]
pub struct FittingDrive {
    /// `None`: the game names it nowhere.
    pub name: Option<String>,
    /// What it burns per Gm, as [`quantum_burns`].
    pub burns: f64,
    /// How long it spools, s.
    pub spool: f64,
    travel: Quantum,
}

impl FittingDrive {
    /// How long a jump of so many m takes, s.
    pub fn time(&self, distance: f64) -> f64 {
        self.travel.time(distance)
    }
}

/// The drives a ship can have, as they are sold: the one it comes with, and
/// all of its size that have a name.
pub fn quantum_drives(cooked: &CookedData, class: &str) -> Vec<FittingDrive> {
    let index = &cooked.ships;
    let Some(stock) = quantum(cooked, class).map(|q| q.drive) else {
        return Vec::new();
    };
    let size = index.components.get(&stock).map(|s| s.size);
    (index.components.iter())
        .filter(|(_, sheet)| sheet.quantum.is_some() && Some(sheet.size) == size)
        .filter_map(|(guid, _)| {
            let name = cooked.item_name(&guid.to_string());
            if name.is_none() && *guid != stock {
                return None;
            }
            let alone = Mounted {
                port: String::new(),
                item: Some(*guid),
                children: Vec::new(),
            };
            let travel = drive_of(cooked, &[alone])?;
            Some(FittingDrive {
                name,
                burns: burns(&travel)?,
                spool: f64::from(travel.travel.spool_up_time),
                travel,
            })
        })
        .collect()
}

fn quantum(cooked: &CookedData, class: &str) -> Option<Quantum> {
    let index = &cooked.ships;
    // One of a mission is not listed (`DRAK_Caterpillar_Unmanned_Salvage`):
    // it is the ship its name begins with. That is a maker and a ship.
    let names = std::iter::successors(Some(class), |name| Some(name.rsplit_once('_')?.0));
    let (_, vehicle) = (names.take_while(|name| name.contains('_')))
        .find_map(|name| index.by_record_name(name))?;
    drive_of(cooked, &vehicle.stock)
}

fn drive_of(cooked: &CookedData, loadout: &[Mounted]) -> Option<Quantum> {
    let index = &cooked.ships;
    Quantum::compute(loadout, &index.vehicles, &index.components, &index.profiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ship_nobody_knows_has_none() {
        assert_eq!(flight(&CookedData::default(), "AEGS_Nothing"), None);
        assert_eq!(quantum_range(&CookedData::default(), "AEGS_Nothing"), None);
    }

    #[test]
    #[ignore = "needs STARLUME_REAL_P4K and STARLUME_REAL_CACHE"]
    fn every_ship_that_flies_brakes() {
        let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: env("STARLUME_REAL_P4K").into(),
            build_id: "None".into(),
            version: std::env::var("STARLUME_REAL_VERSION").unwrap_or_else(|_| "real.1".into()),
        };
        let service = svc_data::DataService::new(env("STARLUME_REAL_CACHE").into());
        let cooked = service.load(&install, |_| {}).expect("read the game data");
        let all = &cooked.ships.listed;
        let brake: Vec<_> = (all.iter())
            .filter_map(|e| {
                let flight = flight(&cooked, &e.record_name)?;
                let g = flight.acceleration?.backward;
                (g > 0.0).then_some((&e.record_name, g, flight))
            })
            .collect();
        for (name, g, f) in &brake {
            let drag = f.drag(1.0, 1.0) * 1e4;
            let push = f.acceleration.as_ref().unwrap();
            println!(
                "{name} {g:.2} G, up {:.2}, ahead {:.2}, drag {drag:.2}e-4, {:.3} left, {:.0} m/s",
                push.up,
                push.forward,
                f.thrust_share(1.5),
                f.max_speed
            );
        }
        println!("{} of {}", brake.len(), all.len());
        assert!(brake.len() > 150 && brake.iter().all(|(_, g, _)| (0.1..30.0).contains(g)));
    }
}
