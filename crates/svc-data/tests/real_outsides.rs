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
//! there to look at. `PLACES=Seraphim,CRU-L1` takes only those.

use std::time::Instant;

use svc_data::{DataService, InstallRef};
use svc_maps::{SpotKind, StarKind};

/// An outpost stands on the ground, but for the laser platforms above it and
/// what is on ArcCorp, which has no terrain.
fn on_ground(p: &svc_maps::StarPlace, o: &svc_maps::Outside, city: Option<&str>) -> bool {
    o.ground.is_some() || p.name.ends_with(" OLP") || (city.is_some() && p.at.as_deref() == city)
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
    let city = (map.systems.iter().flat_map(|s| &s.bodies))
        .find(|b| b.name == "ArcCorp")
        .map(|b| b.id.clone());
    let bodies = cooked.ships.travel.bodies().clone();
    drop(cooked);
    let mut wrong = vec![];
    for (system, p) in (map.systems.iter()).flat_map(|s| s.places.iter().map(|p| (&s.name, p))) {
        let picked = |o: &str| o.split(',').any(|n| p.name.contains(n));
        if !p.outside || only.as_deref().is_some_and(|o| !picked(o)) {
            continue;
        }
        let start = Instant::now();
        let o = match service.build_outside(&install, &p.id, &p.maps, &bodies) {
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
            o.ground.is_some(),
        );
        // The Lazarus Complex is no part of the hub one goes there from.
        let apart = p.maps.iter().filter(|m| *m == "lazarus").count();
        let bare = o.shapes.len() < 2
            || (p.kind == StarKind::Outpost && !on_ground(p, &o, city.as_deref()));
        if bare || count(SpotKind::Inside) + apart != p.maps.len() {
            wrong.push(format!("{}: too little of it", p.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
