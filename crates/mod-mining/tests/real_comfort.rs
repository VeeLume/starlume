//! Ignored-by-default timing of the comfort solve (every rock that spawns,
//! one loadout) against real game data: a Golem, a Prospector and a MOLE
//! with one, two and three heads firing. Shares svc-data's real-data cache.
//! Run it in a release-speed profile; `profiling` keeps line tables for a
//! sampling profiler:
//! ```text
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo test -p mod-mining --profile profiling --test real_comfort -- --ignored --nocapture
//! ```

#[path = "../../svc-data/tests/real_install/mod.rs"]
mod real_install;

use std::time::Instant;

use mod_mining::{
    Catalog, EntryInput, LaserInput, LoadoutInput, RockInput, Sources, comfort, mass_band, solve,
};
use svc_data::DataService;

#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn comfort_timings() {
    let install = real_install::install();
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let start = Instant::now();
    let cooked = service.load(&install, |_| {}).expect("load real install");
    eprintln!("load: {} ms", start.elapsed().as_millis());

    let start = Instant::now();
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).unwrap();
    let h = &cooked.holotable;
    let src = Sources {
        index: &cooked.mining,
        providers: h.gathering.as_ref().unwrap(),
        tags: h.tags.as_ref().unwrap(),
        resources: h.resources.as_ref().unwrap(),
        locations: h.locations.as_ref().unwrap(),
        locale: &cooked.locale,
        places: cooked.mining.places.as_ref(),
    };
    eprintln!("catalog + sources: {} ms", start.elapsed().as_millis());

    let laser = |name: &str| {
        catalog
            .lasers
            .iter()
            .find(|l| l.name.contains(name))
            .unwrap_or_else(|| panic!("no laser named {name}"))
            .id
            .clone()
    };
    let head = |name: &str, off: bool| LaserInput {
        laser: laser(name),
        off,
        ..Default::default()
    };
    let ship = |lasers: Vec<LaserInput>| LoadoutInput {
        lasers,
        gadget: None,
        lead: None,
    };
    let mole = |on: usize| {
        ship(
            ["Arbor MH2", "Hofstede-S2", "Hofstede-S2"]
                .iter()
                .enumerate()
                .map(|(i, n)| head(n, i >= on))
                .collect(),
        )
    };
    let loadouts = [
        ("Golem (Pitman)", ship(vec![head("Pitman", false)])),
        (
            "Prospector (Arbor MH1)",
            ship(vec![head("Arbor MH1", false)]),
        ),
        ("MOLE, 1 head", mole(1)),
        ("MOLE, 2 heads", mole(2)),
        ("MOLE, 3 heads", mole(3)),
    ];
    for (label, loadout) in &loadouts {
        let start = Instant::now();
        let rows = comfort(&src, &catalog, loadout, &|| false).expect("comfort");
        eprintln!(
            "{label:<24} {:>6} ms  ({} distributions)",
            start.elapsed().as_millis(),
            rows.len()
        );
        assert!(!rows.is_empty());
    }
}

/// The band and the outcome fly the same plan: at any mass the band's share
/// is the outcome's, give or take the draw. A ship with several heads read
/// near certain on the band and 67 of 100 in the outcome before.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn the_band_says_what_the_outcome_says() {
    let install = real_install::install();
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let cooked = service.load(&install, |_| {}).expect("load real install");
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).unwrap();
    let find = |items: Vec<(&str, &str)>, name: &str| -> String {
        items
            .iter()
            .find(|(_, n)| n.contains(name))
            .unwrap_or_else(|| panic!("nothing named {name}"))
            .0
            .to_owned()
    };
    let laser = |n: &str| LaserInput {
        laser: find(
            catalog
                .lasers
                .iter()
                .map(|l| (l.id.as_str(), l.name.as_str()))
                .collect(),
            n,
        ),
        ..Default::default()
    };
    let element = |n: &str| {
        find(
            catalog
                .element_names
                .iter()
                .map(|e| (e.id.as_str(), e.name.as_str()))
                .collect(),
            n,
        )
    };
    let ships = [
        vec![laser("Arbor MH1")],
        vec![laser("Arbor MH2"), laser("Hofstede-S2")],
        vec![
            laser("Arbor MH2"),
            laser("Hofstede-S2"),
            laser("Hofstede-S2"),
        ],
    ];
    let mut simulated = 0;
    for ore in ["Quantainium", "Titanium", "Iron"] {
        for (n, lasers) in ships.iter().enumerate() {
            for surface in [false, true] {
                let loadout = LoadoutInput {
                    lasers: lasers.clone(),
                    gadget: None,
                    lead: None,
                };
                let rock = |mass: f32| RockInput {
                    mass,
                    entries: vec![EntryInput {
                        element: element(ore),
                        percent: 35.0,
                        ..Default::default()
                    }],
                    surface: Some(surface),
                };
                let band = mass_band(&catalog, &loadout, &rock(20_000.0), None, &|| false).unwrap();
                for seg in band.segments.iter().step_by(4) {
                    let Some(share) = seg.share else { continue };
                    let at = rock((seg.from + seg.to) / 2.0);
                    let report = solve(&catalog, &loadout, &at, &[]).unwrap();
                    let d = report.yours.unwrap().eval.difficulty.unwrap();
                    simulated += 1;
                    assert!(
                        (share - d.controlled).abs() <= 0.16,
                        "{ore}, {} heads, {} t: band {share}, outcome {}",
                        n + 1,
                        at.mass,
                        d.controlled
                    );
                }
            }
        }
    }
    eprintln!("{simulated} masses agree");
    assert!(simulated > 20);
}
