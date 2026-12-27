//! The ground of every planet and moon, from a real Star Citizen install:
//!
//! ```text
//! STARLUME_REAL_P4K="…\StarCitizen\LIVE\Data.p4k" STARLUME_REAL_CACHE=<folder> \
//!   cargo test -p svc-data --test real_reliefs -- --ignored --nocapture
//! ```
//!
//! `STARLUME_REAL_CACHE` as for `real_outsides`; the reliefs stay there.
//! `BODIES=Daymar,Hurston` takes only those.

use std::time::Instant;

use svc_data::{DataService, InstallRef};

/// What has no ground: a city all around, and two gas giants.
const NONE: [&str; 3] = ["ArcCorp", "Crusader", "Pyro V"];

/// The mean colour, or in percent how much of it all is water. Not weighed by
/// how small the rows at the poles are.
fn mean(tints: &[u8], what: usize) -> [u64; 3] {
    let n = (tints.len() / 4).max(1) as u64;
    let sum = |f: &dyn Fn(&[u8]) -> u64| tints.chunks(4).map(f).sum::<u64>() / n;
    match what {
        0 => [0, 1, 2].map(|i| sum(&|t| u64::from(t[i]))),
        _ => [sum(&|t| if t[3] > 127 { 100 } else { 0 }); 3],
    }
}

#[test]
#[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K and STARLUME_REAL_CACHE"]
fn every_body_with_ground_has_a_relief() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let cache = std::env::var("STARLUME_REAL_CACHE").expect("set STARLUME_REAL_CACHE");
    let version = std::env::var("STARLUME_REAL_VERSION").unwrap_or_else(|_| "real.1".into());
    let only = std::env::var("BODIES").ok();
    let install = InstallRef {
        channel_key: "live".into(),
        p4k_path: p4k.into(),
        build_id: "None".into(),
        version,
    };
    let service = DataService::new(cache.into());
    let cooked = service.load(&install, |_| {}).expect("read the game data");
    let map = cooked.star_map().map;
    let mut wrong = vec![];
    for b in map.systems.iter().flat_map(|s| &s.bodies) {
        if (only.as_deref()).is_some_and(|o| !o.split(',').any(|n| n == b.name)) {
            continue;
        }
        let Some(of) = cooked.star_body(&b.id) else {
            wrong.push(format!("{} has no body in the travel data", b.name));
            continue;
        };
        let start = Instant::now();
        let relief = match service.build_relief(&install, of) {
            Ok(r) => r,
            Err(e) => {
                wrong.push(format!("{}: {e:#}", b.name));
                continue;
            }
        };
        if relief.is_none() != NONE.contains(&b.name.as_str()) {
            wrong.push(format!("{}: ground {}", b.name, relief.is_some()));
        }
        let Some(r) = relief else {
            eprintln!("{} {}: no ground, {:.1?}", b.id, b.name, start.elapsed());
            continue;
        };
        eprintln!(
            "{} {}: {:.1?}, {:?} on the whole, {}% water{}, {:.0} to {:.0} m, usually {:.0} to {:.0} m, radius {:.0} km",
            b.id,
            b.name,
            start.elapsed(),
            mean(&r.tints, 0),
            mean(&r.tints, 1)[0],
            if r.frozen { " (ice)" } else { "" },
            r.floor,
            r.ceiling,
            r.usual[0],
            r.usual[1],
            r.radius / 1000.0,
        );
        // The highest mountains are a few km; anything else is misread.
        if r.usual[1] - r.usual[0] < 50.0 || r.ceiling - r.floor > 40_000.0 {
            wrong.push(format!("{}: {} to {} m", b.name, r.floor, r.ceiling));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
