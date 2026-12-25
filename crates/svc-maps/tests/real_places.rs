//! Every place's map from a real Star Citizen install.
//!
//! ```text
//! STARLUME_REAL_P4K="…\StarCitizen\LIVE\Data.p4k" \
//!   cargo test -p svc-maps --test real_places -- --ignored --nocapture
//! ```
//!
//! `MAPS=checkmate,lobby` builds only those; `MAPS_OUT=<folder>` keeps each
//! map as JSON, to look at or to compare two versions of the builder.

use std::time::Instant;

use sc_holotable::asset::AssetSource;

#[test]
#[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K"]
fn every_place_has_floors_walls_and_something_on_it() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let only = std::env::var("MAPS").ok();
    let out = std::env::var("MAPS_OUT").ok();
    let assets = AssetSource::open(std::path::Path::new(&p4k)).expect("open the archive");
    let mut wrong = vec![];
    for site in svc_maps::SITES {
        if (only.as_deref()).is_some_and(|o| !o.split(',').any(|id| id == site.id)) {
            continue;
        }
        let start = Instant::now();
        let map = match site.build(&assets) {
            Ok(map) => map,
            Err(e) => {
                wrong.push(format!("{}: {e:#}", site.id));
                continue;
            }
        };
        let count = |f: fn(&svc_maps::Floor) -> usize| map.floors.iter().map(f).sum::<usize>();
        let (doors, stairs) = (count(|f| f.doors.len()), count(|f| f.stairs.len()));
        let places = count(|f| f.places.len());
        eprintln!(
            "{}: {:.1?}, {} floors, {:.0} m2, {doors} doors, {stairs} stairs, {} rooms, {} places, {} unread",
            site.id,
            start.elapsed(),
            map.floors.len(),
            map.ground(),
            count(|f| f.rooms.len()),
            places,
            map.unread
        );
        // Every place has a floor worth drawing, walls, and something on it.
        // Doors are no sign: a security post's only way in is a lift.
        if map.ground() < 500.0 || places == 0 || map.floors.iter().all(|f| f.walls.is_empty()) {
            wrong.push(format!("{}: next to nothing on it", site.id));
        }
        if let Some(out) = &out {
            let json = serde_json::to_vec(&map).unwrap();
            std::fs::write(
                std::path::Path::new(out).join(format!("{}.json", site.id)),
                json,
            )
            .expect("write the map");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
