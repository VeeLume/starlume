//! The install the real-data tests read, for every crate's tests:
//! `#[path = "../../svc-data/tests/real_install/mod.rs"] mod real_install;`.

use svc_data::InstallRef;

/// The install `STARLUME_REAL_P4K` names. A patched p4k is another build: a
/// fixed id keeps answering with the game the cache was first made from.
pub fn install() -> InstallRef {
    let p4k =
        std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K to a real Data.p4k path");
    let patched = std::fs::metadata(&p4k)
        .and_then(|m| m.modified())
        .expect("read the p4k's date")
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a date after 1970")
        .as_secs();
    InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.into(),
        build_id: format!("real-test-{patched}"),
        version: "real-test".into(),
    }
}
