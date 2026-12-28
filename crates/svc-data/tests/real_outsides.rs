//! Every station, gateway and outpost from outside, from a real Star Citizen
//! install.
//!
//! ```text
//! STARLUME_REAL_P4K="…\StarCitizen\LIVE\Data.p4k" STARLUME_REAL_CACHE=<folder> \
//!   cargo test -p svc-data --test real_outsides -- --ignored --nocapture
//! ```
//!
//! `STARLUME_REAL_CACHE` is a copy of the app's `cache` folder, or an empty
//! one: the game data is read into it first (minutes). The outsides stay
//! there to look at. `PLACES=Seraphim,CRU-L1` takes only those, `SHARD=0/2`
//! every second one, for two runs side by side.

use std::time::Instant;

use svc_data::{DataService, InstallRef, RecordCollection};
use svc_maps::{SpotKind, StarKind};

/// What has no ground: a city all around, and two gas giants.
const NONE: [&str; 3] = ["ArcCorp", "Crusader", "Pyro V"];

/// An outpost stands on the ground, but for the laser platforms above it and
/// what is on a body without any, such as Orison's platforms.
fn on_ground(p: &svc_maps::StarPlace, o: &svc_maps::Outside, groundless: &[String]) -> bool {
    let none = (p.at.as_ref()).is_some_and(|at| groundless.contains(at));
    o.stands.is_some() != none || p.name.ends_with(" OLP")
}

#[test]
#[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K and STARLUME_REAL_CACHE"]
fn every_station_has_an_outside_and_its_floor_plans_lie_in_it() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let cache = std::env::var("STARLUME_REAL_CACHE").expect("set STARLUME_REAL_CACHE");
    let version = std::env::var("STARLUME_REAL_VERSION").unwrap_or_else(|_| "real.1".into());
    let only = std::env::var("PLACES").ok();
    let install = InstallRef {
        channel_key: "live".into(),
        p4k_path: p4k.into(),
        build_id: "None".into(),
        version,
    };
    let service = DataService::new(cache.into());
    let cooked = service.load(&install, |_| {}).expect("read the game data");
    let map = cooked.star_map().map;
    let groundless: Vec<String> = (map.systems.iter().flat_map(|s| &s.bodies))
        .filter(|b| NONE.contains(&b.name.as_str()))
        .map(|b| b.id.clone())
        .collect();
    let bodies = cooked.ships.travel.bodies().clone();
    drop(cooked);
    let shard = std::env::var("SHARD").ok().map(|s| {
        let (k, n) = s.split_once('/').expect("SHARD=0/2");
        (k.parse::<usize>().unwrap(), n.parse::<usize>().unwrap())
    });
    let ids: Vec<String> = (map.systems.iter().flat_map(|s| &s.places))
        .filter(|p| p.outside)
        .map(|p| p.id.clone())
        .collect();
    let mut wrong = vec![];
    let all = (map.systems.iter()).flat_map(|s| s.places.iter().map(|p| (&s.name, p)));
    for (i, (system, p)) in all.filter(|(_, p)| p.outside).enumerate() {
        let picked = |o: &str| o.split(',').any(|n| p.name.contains(n));
        if only.as_deref().is_some_and(|o| !picked(o)) || shard.is_some_and(|(k, n)| i % n != k) {
            continue;
        }
        let start = Instant::now();
        let o = match service.build_outside(&install, &p.id, &p.maps, &ids, &bodies) {
            Ok(o) => o,
            Err(e) => {
                wrong.push(format!("{}: {e:#}", p.name));
                continue;
            }
        };
        let count = |k: SpotKind| o.spots.iter().filter(|s| s.kind == k).count();
        let triangles: u64 = (o.shapes.iter())
            .map(|s| u64::from(s.indices[1] / 3) * u64::from(s.parts[1]))
            .sum();
        eprintln!(
            "{system} {} {}: {:.1?}, {} parts, {} shapes, {}k triangles, {} kB, {:.0} m around, {} hangars, {} pads, {} docks, {} of {} plans, ground {}",
            p.id,
            p.name,
            start.elapsed(),
            o.shapes.iter().map(|s| s.parts[1]).sum::<u32>(),
            o.shapes.len(),
            triangles / 1000,
            o.data.len() / 1024,
            o.radius,
            count(SpotKind::Hangar),
            count(SpotKind::Pad),
            count(SpotKind::Docking),
            count(SpotKind::Inside),
            p.maps.len(),
            o.stands.is_some(),
        );
        if let Some(stands) = &o.stands {
            // The star map has it at the same spot, or a mark would jump.
            let on = p.offset.unwrap_or_default().map(f64::from);
            let off = (0..3).map(|i| (stands.at[i] - on[i] * 1000.0).powi(2));
            let off = off.sum::<f64>().sqrt();
            // Its own z is up there. A few camps lean with their slope
            // (Bullock's Reach by 16 degrees).
            let far = stands.at.iter().map(|x| x * x).sum::<f64>().sqrt();
            let up: f64 = (0..3).map(|i| stands.turn[i][2] * stands.at[i] / far).sum();
            // The ground around it, for zooming in on it from its globe.
            let body = bodies.values().find(|b| Some(b.guid.to_string()) == p.at);
            let start = Instant::now();
            let land = body.and_then(|b| service.land(&install, b, stands.at).unwrap());
            let Some(land) = land else {
                wrong.push(format!("{}: no ground", p.name));
                continue;
            };
            let [low, high] = land.spans[land.spans.len() - 1];
            eprintln!(
                "  ground in {:.2?}: {} squares, {} kB, {low:.0} to {high:.0} m close by, {off:.1} m off, {:.1} degrees askew",
                start.elapsed(),
                land.spans.len(),
                land.packed().len() / 1024,
                up.min(1.0).acos().to_degrees(),
            );
            if off > 50.0 || up < 0.9 {
                wrong.push(format!("{}: {off} m off, up {up}", p.name));
            }
        }
        // The Lazarus Complex is no part of the hub one goes there from.
        let apart = p.maps.iter().filter(|m| *m == "lazarus").count();
        let bare =
            o.shapes.len() < 2 || (p.kind == StarKind::Outpost && !on_ground(p, &o, &groundless));
        if bare || count(SpotKind::Inside) + apart != p.maps.len() {
            wrong.push(format!("{}: too little of it", p.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
