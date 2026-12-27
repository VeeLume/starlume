//! What a flight computer asks of a ship by the class name the game's
//! telemetry gives it.

use svc_data::CookedData;
use svc_data::ships::Flight;

/// m/s² per G.
const G: f64 = 9.806_65;

/// How hard the ship brakes with its nose ahead, without boost, m/s². With
/// its stock parts and no cargo: the telemetry tells neither. `None` for a
/// ship this build has no thrust of.
pub fn brakes(cooked: &CookedData, class: &str) -> Option<f64> {
    let index = &cooked.ships;
    let (guid, vehicle) = index.by_record_name(class)?;
    let frames = index.frames.get(guid)?;
    let flight = Flight::compute(
        vehicle,
        &vehicle.stock,
        &index.vehicles,
        cooked.holotable.items.as_ref()?,
        &index.components,
        frames,
    )?;
    Some(flight.acceleration?.backward * G).filter(|b| *b > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ship_nobody_knows_has_none() {
        assert_eq!(brakes(&CookedData::default(), "AEGS_Nothing"), None);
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
            .filter_map(|e| Some((&e.record_name, brakes(&cooked, &e.record_name)? / G)))
            .collect();
        for (name, g) in &brake {
            println!("{name} {g:.2}");
        }
        println!("{} of {}", brake.len(), all.len());
        assert!(brake.len() > 150 && brake.iter().all(|(_, g)| (0.1..30.0).contains(g)));
    }
}
