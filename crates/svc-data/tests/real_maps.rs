//! A place's map through the service, from a real Star Citizen install:
//! built once, then read from its file.
//!
//! ```text
//! STARLUME_REAL_P4K="…\StarCitizen\LIVE\Data.p4k" \
//!   cargo test -p svc-data --test real_maps -- --ignored --nocapture
//! ```
//!
//! `MAP=checkmate` picks the place (the Onyx lobby otherwise). Every map on
//! its own is `svc-maps`' `real_places` test.

use std::time::{Duration, Instant};

use svc_data::{DataService, InstallRef};

#[test]
#[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K"]
fn a_map_is_built_once_and_read_from_its_file_after() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let id = std::env::var("MAP").unwrap_or_else(|_| "onyx-lobby".into());
    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.into(),
        build_id: "real-test-build".into(),
        version: "real-test".into(),
    };
    let root = tempfile::tempdir().unwrap();
    let service = DataService::new(root.path().to_path_buf());
    assert!(service.map(&install, &id).is_none(), "nothing built yet");

    let start = Instant::now();
    let built = service.build_map(&install, &id).expect("build the map");
    let building = start.elapsed();
    let file = walk(root.path()).expect("the map's file");
    service.evict();
    let start = Instant::now();
    let read = service.map(&install, &id).expect("read the map back");
    let reading = start.elapsed();
    eprintln!(
        "{id}: built in {building:.1?}, {} kB, read back in {reading:.1?}",
        file / 1024
    );
    assert_eq!(built, read);
    assert!(read.ground() > 1000.0);
    assert!(reading < Duration::from_secs(1));
}

/// The size of the one map file below `dir`.
fn walk(dir: &std::path::Path) -> Option<u64> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let path = e.path();
        if path.is_dir() {
            return walk(&path);
        }
        let name = e.file_name().into_string().ok()?;
        (name.starts_with("map-") && name.ends_with(".cook")).then(|| e.metadata().unwrap().len())
    })
}
