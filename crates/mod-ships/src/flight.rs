//! What a flight computer asks of a ship by the class name the game's
//! telemetry gives it.

use svc_data::CookedData;
use svc_data::ships::{Flight, Quantum};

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
    Some(quantum(cooked, class)?.fuel(1e9) * 1e6).filter(|burns| *burns > 0.0)
}

fn quantum(cooked: &CookedData, class: &str) -> Option<Quantum> {
    let index = &cooked.ships;
    let (_, vehicle) = index.by_record_name(class)?;
    Quantum::compute(
        &vehicle.stock,
        &index.vehicles,
        &index.components,
        &index.profiles,
    )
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
