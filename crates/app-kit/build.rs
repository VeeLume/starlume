//! Marks builds made outside GitHub Actions (`starlume_local`), so a release
//! build from a checkout runs as "Starlume Dev" and leaves the installed app
//! alone. See `is_dev_build` in lib.rs.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(starlume_local)");
    println!("cargo::rerun-if-env-changed=GITHUB_ACTIONS");
    println!("cargo::rerun-if-env-changed=STARLUME_RELEASE");
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if !set("GITHUB_ACTIONS") && !set("STARLUME_RELEASE") {
        println!("cargo::rustc-cfg=starlume_local");
    }
}
