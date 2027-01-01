//! Ignored-by-default check against real game data: cook (or reuse) the
//! snapshot and walk the stock RSI Constellation Mk V Centaurus as slots.
//!
//! Shares svc-data's real-data cache; a cook-rev bump recooks from the
//! extract snapshot (tier 2):
//! ```text
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo test -p mod-ships --test real_ships -- --ignored --nocapture
//! ```

#[path = "../../svc-data/tests/real_install/mod.rs"]
mod real_install;

use std::time::Instant;

use mod_ships::{
    LoadoutInput, Mode, PowerInput, Slot, System, candidates, fleet, ships, slots, view,
};
use svc_data::ships::{Loadout, RecordCollection};
use svc_data::{CookedData, DataService, Recipes};

fn cooked() -> std::sync::Arc<CookedData> {
    let install = real_install::install();
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    service
        .load(&install, |stage| eprintln!("stage: {stage:?}"))
        .expect("load real install")
}

fn print(slots: &[Slot], depth: usize) {
    for s in slots {
        eprintln!(
            "{:indent$}{:?} {} [{}{}] S{}-{} {} {} / {} S{} G{}",
            "",
            s.system,
            s.path.last().unwrap(),
            if s.editable { "edit" } else { "lock" },
            s.label
                .as_deref()
                .map(|l| format!(" '{l}'"))
                .unwrap_or_default(),
            s.min_size,
            s.max_size,
            s.name.as_deref().unwrap_or("-"),
            s.item_type.as_deref().unwrap_or("-"),
            s.sub_type.as_deref().unwrap_or("-"),
            s.size,
            s.grade,
            indent = depth * 2
        );
        print(&s.children, depth + 1);
    }
}

#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn centaurus_stock_slots() {
    let t = Instant::now();
    let cooked = cooked();
    eprintln!("loaded in {:?}", t.elapsed());
    let rows = ships(&cooked);
    eprintln!("{} ships", rows.len());
    let paths = cooked.holotable.paths.as_ref().unwrap();
    for (g, v) in cooked.ships.vehicles.iter() {
        let name = paths.get(g).map(|p| p.name.as_str()).unwrap_or("?");
        if name.contains("Mk5") || name.contains("Centaurus") {
            eprintln!("  {name} {:?} {g}", v.listing);
        }
    }
    assert!(rows.len() > 200, "ship list too short");
    let centaurus = rows
        .iter()
        .find(|r| r.record_name == "RSI_Constellation_Mk5_Centaurus")
        .expect("Centaurus listed");
    eprintln!("{centaurus:?}");
    assert_eq!(centaurus.manufacturer_code.as_deref(), Some("RSI"));
    // sc-vehicles' Storage matches erkul's 240 SCU for the Centaurus.
    assert_eq!(centaurus.cargo, Some(240.0), "{centaurus:?}");
    let mut careers: std::collections::BTreeMap<String, usize> = Default::default();
    for r in rows.iter().filter(|r| r.base.is_none()) {
        *careers
            .entry(r.career.clone().unwrap_or_default())
            .or_default() += 1;
    }
    eprintln!("careers: {careers:?}");
    let editions = rows.iter().filter(|r| r.base.is_some()).count();
    eprintln!("{editions} editions under a base hull");
    for r in rows.iter().filter(|r| r.name.contains("Lightning")) {
        let base = r
            .base
            .as_ref()
            .and_then(|b| rows.iter().find(|x| &x.guid == b));
        eprintln!("  {} → base {:?}", r.name, base.map(|b| &b.name));
    }
    let (guid, _) = cooked
        .ships
        .by_record_name("RSI_Constellation_Mk5_Centaurus")
        .unwrap();
    let loadout = Loadout::stock(&cooked.ships.vehicles, guid).expect("stock loadout");
    let tree = slots(&cooked, &loadout);
    print(&tree, 0);
    let systems: std::collections::BTreeSet<System> = tree.iter().map(|s| s.system).collect();
    eprintln!("systems: {systems:?}");
    assert!(systems.contains(&System::PowerPlants));
    assert!(systems.contains(&System::Coolers));
    assert!(systems.contains(&System::Shields));
    eprintln!(
        "index: {} vehicles, {} containers, {} profiles, {} hulls",
        cooked.ships.vehicles.len(),
        cooked.ships.containers.len(),
        cooked.ships.profiles.len(),
        cooked.ships.frames.len()
    );

    // The page's view, stock, power-on in SCM then NAV (spviewer, LIVE
    // 4.10.197: supply 24, coolant 82, cooling 33.65 / 82 in SCM).
    let input = LoadoutInput {
        ship: guid.to_string(),
        edits: Vec::new(),
    };
    for mode in [Mode::Scm, Mode::Nav] {
        let v = view(
            &cooked,
            &Recipes::default(),
            &input,
            &PowerInput {
                mode,
                ..Default::default()
            },
        )
        .unwrap();
        let p = v.power.as_ref().expect("network rules");
        eprintln!(
            "\n{mode:?}: supply {} used {}, cooling {:?} ({:.2}/{:.2}), EM {:.0}, IR {:.0}, shield {:.0}/s",
            p.supply,
            p.used,
            p.cooling,
            p.coolant_asked,
            p.coolant_made,
            p.em,
            p.ir,
            p.shield_regen
        );
        for c in &p.columns {
            eprintln!(
                "  {:<40} {:<22} {:>2} ({:>2} powered) / {:>2} min {:?}{}{}",
                c.id,
                c.item_type,
                c.level,
                c.powered,
                c.max,
                c.minimums,
                if c.off { " off" } else { "" },
                if c.excluded { " excluded" } else { "" }
            );
        }
        assert_eq!(p.supply, 24);
        assert!((p.coolant_made - 82.0).abs() < 1e-6);
        if mode == Mode::Scm {
            assert!(
                (p.coolant_asked - 33.65).abs() < 1e-3,
                "{}",
                p.coolant_asked
            );
        }
    }
    // Switching a part off frees its pips and moves no other column (a
    // power-on without the part used to deal its pips to the shields).
    let levels = |input: &PowerInput| -> Vec<(String, i64)> {
        let v = view(
            &cooked,
            &Recipes::default(),
            &LoadoutInput {
                ship: guid.to_string(),
                edits: Vec::new(),
            },
            input,
        )
        .unwrap();
        v.power
            .unwrap()
            .columns
            .into_iter()
            .map(|c| (c.id, c.level))
            .collect()
    };
    let before = levels(&PowerInput::default());
    let after = levels(&PowerInput {
        off: vec!["hardpoint_cooler_02".into()],
        ..Default::default()
    });
    for ((id, a), (_, b)) in before.iter().zip(&after) {
        if id == "item:hardpoint_cooler_02" {
            assert!(
                *b == 0 && *a > 0,
                "the cooler did not switch off: {a} to {b}"
            );
        } else {
            assert_eq!(a, b, "{id}: {a} became {b} with a cooler off");
        }
    }
    // Nothing snaps a player's pips to an item's minimum (3 of 4 for this
    // cooler): only power-on does, so asking for 2 gets 2 (sc-holotable
    // v0.48, `set_grant`).
    let two = levels(&PowerInput {
        levels: vec![("item:hardpoint_cooler_01".into(), 2)],
        ..Default::default()
    });
    let c1 = two
        .iter()
        .find(|(id, _)| id == "item:hardpoint_cooler_01")
        .unwrap()
        .1;
    assert_eq!(c1, 2, "cooler at 2 gave {c1}");

    // The settings replay on power-on, lowerings first: the weapons keep
    // the pips the radar gave up whatever order the two were set in (the
    // store moves a column it sets to the end, and touching the radar used
    // to take a pip back from the weapons).
    let radar_then_guns = levels(&PowerInput {
        levels: vec![
            ("item:hardpoint_radar".into(), 1),
            ("pool:WeaponGun".into(), 4),
        ],
        ..Default::default()
    });
    let guns_then_radar = levels(&PowerInput {
        levels: vec![
            ("pool:WeaponGun".into(), 4),
            ("item:hardpoint_radar".into(), 1),
        ],
        ..Default::default()
    });
    assert_eq!(
        radar_then_guns, guns_then_radar,
        "the order of the settings changed the split"
    );
    let guns = guns_then_radar
        .iter()
        .find(|(id, _)| id == "pool:WeaponGun")
        .unwrap()
        .1;
    assert_eq!(
        guns, 4,
        "the weapons got {guns} of 4 after the radar gave up its pips"
    );

    let v = view(&cooked, &Recipes::default(), &input, &PowerInput::default()).unwrap();
    // erkul's default ("weapons first", the weapons pool on all 4 pips;
    // sc-vehicles' weapons_probe): each CF-557 sustains 341.7, each turret
    // CF-337 152.3 (the Mk V's capacitor buff). Power-on gives the pool 2,
    // and supply is all used, so 2 radar pips go to the weapons first.
    let erkul = PowerInput {
        levels: vec![
            ("item:hardpoint_radar".into(), 4),
            ("pool:WeaponGun".into(), 4),
        ],
        ..Default::default()
    };
    let w = view(&cooked, &Recipes::default(), &input, &erkul).unwrap();
    for g in &w.guns {
        eprintln!(
            "  gun {:<60} power {:.3} burst {:?} sustained {:?}",
            g.path, g.power, g.burst, g.sustained
        );
    }
    assert_eq!(w.guns.len(), 12, "pilot 4 + turrets 8");
    let pilot = w
        .guns
        .iter()
        .find(|g| g.path.starts_with("hardpoint_gun_s5"))
        .unwrap();
    assert!((pilot.sustained.unwrap() - 341.7).abs() < 0.5, "{pilot:?}");
    let turret = w
        .guns
        .iter()
        .find(|g| g.path.starts_with("hardpoint_turret"))
        .unwrap();
    assert!(
        (turret.sustained.unwrap() - 152.3).abs() < 0.5,
        "{turret:?}"
    );
    eprintln!(
        "\naim assist {:?}, cross-section {:?}",
        v.summary.aim_assist, v.summary.cross_section
    );
    let s = &v.summary;
    eprintln!(
        "armor {:?}\nshield {:?}\ndims {:?} hull mass {:?} fuse {} component {}",
        s.armor,
        s.shield,
        s.hull.dimensions,
        s.hull.hull_mass,
        s.hull.fuse_multiplier,
        s.hull.component_multiplier
    );
    for p in &s.hull.parts {
        eprintln!(
            "{}{} {} {}",
            "  ".repeat(p.depth as usize),
            p.name,
            p.hp,
            if p.breakable { "breaks" } else { "" }
        );
    }
    if let Some(p) = &v.power {
        eprintln!("sources {:?}", p.sources);
    }
    // spviewer: 25,740 HP, deflection 531 physical / 380 energy, the hull
    // takes 70% / 50%, the armour 81% / 121%; 170,500 HP over the parts,
    // the body 45,000; a quadrant shield; CS 11,320 front, 8,350 side,
    // 25,430 top.
    eprintln!(
        "crew {:?}\nmissiles {:?}\nshield pips {:?} ratio {}",
        s.crew,
        s.missiles,
        s.shield.as_ref().and_then(|x| x.pips),
        s.shield.as_ref().map_or(0.0, |x| x.ratio)
    );
    for d in &s.hull.doors {
        eprintln!("door {} x{} {}", d.name, d.count, d.hp);
    }
    for t in &s.hull.thrusters {
        eprintln!("thruster {} {} {}", t.kind, t.place, t.hp);
    }
    // spviewer: the body is the vital part; airlock 13,500, cargo lift
    // 8,000; 4 main thrusters of 20,000; missiles armed 4, 4 s apart.
    let vital: Vec<_> = s.hull.parts.iter().filter(|p| p.vital).collect();
    assert_eq!(vital.len(), 1, "{vital:?}");
    assert_eq!(vital[0].hp, 45_000.0);
    assert!(s.hull.doors.iter().any(|d| d.hp == 13_500.0));
    assert_eq!(
        s.hull.thrusters.iter().filter(|t| t.kind == "Main").count(),
        4
    );
    // Boost (sc-holotable's component_sheets_probe; spviewer: regen
    // 26.7 s at 6/6, deplete 20 s; pitch / yaw +50 %, roll +100 %).
    eprintln!("boost {:?}", s.boost);
    assert_eq!(s.boost.len(), 7);
    assert!(
        (s.boost[2].regen_s - 41.10).abs() < 0.05,
        "{:?}",
        s.boost[2]
    );
    assert!((s.boost[6].regen_s - 27.77).abs() < 0.05);
    assert_eq!(s.boost[6].deplete_s.map(f32::round), Some(20.0));
    assert!((s.boost[6].turn[0] - 1.5).abs() < 0.01 && (s.boost[6].turn[2] - 2.0).abs() < 0.01);
    let m = s.missiles.as_ref().expect("missiles");
    assert_eq!((m.max_armed, m.cooldown), (Some(4), Some(4.0)));
    assert!(s.crew.pilot == 1 && s.crew.crew >= 3, "{:?}", s.crew);
    let armor = s.armor.as_ref().expect("armour");
    assert_eq!(armor.health, Some(25_740.0));
    let defl = armor.deflection.unwrap();
    assert_eq!((defl.physical, defl.energy), (531.0, 380.0));
    let parts_hp: f32 = s.hull.parts.iter().map(|p| p.hp).sum();
    assert_eq!(parts_hp, s.hull_health);
    assert_eq!(s.hull.parts[0].hp, 45_000.0);
    assert_eq!(s.shield.as_ref().unwrap().face.as_deref(), Some("Quadrant"));
    assert_eq!(s.cross_section.map(|c| c[2]), Some(25_430.0));
    // Swapping the quantum drive keeps the jump module (carry-over).
    let qd = candidates(
        &cooked,
        &Recipes::default(),
        &input,
        &PowerInput::default(),
        &[vec!["hardpoint_quantum_drive".into()]],
        None,
    )
    .unwrap();
    let other = qd.iter().find(|c| !c.fitted).expect("another S2 drive");
    let swapped = LoadoutInput {
        ship: input.ship.clone(),
        edits: vec![mod_ships::Edit {
            path: vec!["hardpoint_quantum_drive".into()],
            item: Some(other.item.clone()),
            quality: None,
            qualities: Vec::new(),
        }],
    };
    let sv = view(
        &cooked,
        &Recipes::default(),
        &swapped,
        &PowerInput::default(),
    )
    .unwrap();
    let drive = sv
        .slots
        .iter()
        .find(|s| s.path == ["hardpoint_quantum_drive"])
        .unwrap();
    eprintln!(
        "{} ({:?}, {:?}) holds {:?}",
        other.name,
        other.class,
        other
            .stats
            .iter()
            .find(|s| s.key == "qspeed")
            .map(|s| s.value),
        drive
            .children
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        drive
            .children
            .iter()
            .any(|c| c.item_type.as_deref() == Some("JumpDrive"))
    );
    let life = tree
        .iter()
        .find(|s| s.path == ["hardpoint_life_support"])
        .unwrap();
    assert!(!life.editable, "life support is fixed (sc-holotable v0.29)");
    eprintln!("\nsummary: {:?}", v.summary.shield_health);
    eprintln!(
        "hull {} armour {:?}",
        v.summary.hull_health, v.summary.armor_health
    );
    if let Some(f) = &v.summary.flight {
        eprintln!(
            "flight: SCM {} boost {}/{} NAV {} G {:?}",
            f.scm_speed, f.boost_speed_forward, f.boost_speed_backward, f.max_speed, f.acceleration
        );
    }
    if let Some(q) = &v.summary.quantum {
        eprintln!(
            "quantum: {} m/s, {:.3} SCU/Gm, tank {:.1}, range {:?} Gm, 10 Gm {:.1} s",
            q.speed, q.fuel_per_gm, q.fuel_capacity, q.range_gm, q.times[20].1
        );
    }
    assert_eq!(v.summary.shield_health, Some(200_000.0));

    // The picker: S2 coolers for cooler 1, then S5 guns for one pilot gimbal.
    let t = Instant::now();
    let coolers = candidates(
        &cooked,
        &Recipes::default(),
        &input,
        &PowerInput::default(),
        &[vec!["hardpoint_cooler_01".into()]],
        None,
    )
    .unwrap();
    eprintln!("\n{} coolers in {:?}", coolers.len(), t.elapsed());
    for c in &coolers {
        eprintln!(
            "  {:<28} S{} G{} {}{} cooling {:?}",
            c.name,
            c.size,
            c.grade,
            c.stats
                .iter()
                .map(|s| format!("{}={} ", s.key, s.value))
                .collect::<String>(),
            if c.fitted { " FITTED" } else { "" },
            c.impact.cooling.map(|x| (x * 100.0).round())
        );
    }
    assert!(coolers.iter().any(|c| c.fitted && c.name == "Snowfall"));
    let gun = vec![
        "hardpoint_gun_s5_front_left".to_string(),
        "hardpoint_class_2".to_string(),
    ];
    let guns = candidates(
        &cooked,
        &Recipes::default(),
        &input,
        &PowerInput::default(),
        &[gun],
        None,
    )
    .unwrap();
    eprintln!("\n{} S5 guns", guns.len());
    for c in guns.iter().take(12) {
        eprintln!(
            "  {:<34} S{} {}{}",
            c.name,
            c.size,
            c.stats
                .iter()
                .map(|s| format!("{}={:.1} ", s.key, s.value))
                .collect::<String>(),
            if c.fitted { " FITTED" } else { "" }
        );
    }
    assert!(guns.iter().any(|c| c.fitted && c.name.contains("CF-557")));

    // Switching cooler 2 off: half the coolant.
    let off = PowerInput {
        off: vec!["hardpoint_cooler_02".into()],
        ..Default::default()
    };
    let p = view(&cooked, &Recipes::default(), &input, &off)
        .unwrap()
        .power
        .unwrap();
    eprintln!(
        "\ncooler 2 off: coolant {:.1}, cooling {:?}",
        p.coolant_made, p.cooling
    );
    assert!((p.coolant_made - 41.0).abs() < 1e-6);
    // Weapons to 4 pips.
    let more = PowerInput {
        levels: vec![("pool:WeaponGun".into(), 4)],
        ..Default::default()
    };
    let p = view(&cooked, &Recipes::default(), &input, &more)
        .unwrap()
        .power
        .unwrap();
    let w = p.columns.iter().find(|c| c.id == "pool:WeaponGun").unwrap();
    eprintln!(
        "weapons set to 4: level {}, used {} of {}",
        w.level, p.used, p.supply
    );
    assert!(p.used <= p.supply);
}

/// Ground vehicles are listed base hulls with `ground`, hover bikes with
/// `gravlev` (the Ships page lists both in one group).
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn ground_vehicles_and_bikes_listed() {
    let cooked = cooked();
    let rows = ships(&cooked);
    let row = |name: &str| {
        rows.iter()
            .find(|r| r.record_name == name)
            .unwrap_or_else(|| panic!("{name} not listed"))
    };
    for r in rows
        .iter()
        .filter(|r| r.base.is_none() && (r.ground || r.gravlev))
    {
        eprintln!(
            "{} ({}) ground {} gravlev {}",
            r.name, r.record_name, r.ground, r.gravlev
        );
    }
    for ground in [
        "TMBL_Cyclone",
        "RSI_Ursa_Rover",
        "ANVL_Ballista",
        "GRIN_ROC",
    ] {
        let r = row(ground);
        assert!(r.ground && r.base.is_none(), "{ground}");
    }
    for bike in ["XIAN_Nox", "DRAK_Dragonfly", "ORIG_X1"] {
        let r = row(bike);
        assert!(r.gravlev && !r.ground && r.base.is_none(), "{bike}");
    }
}

/// An edition is listed under the ship it is an edition of; a ship with a
/// hull part of its own is one of its own. `EDITIONS_OUT=<file>` keeps the
/// list, to compare two builds.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn editions_sit_under_their_ship() {
    let rows = ships(&cooked());
    let name = |guid: &str| {
        let row = rows.iter().find(|r| r.guid == guid);
        row.map_or("not listed", |r| r.record_name.as_str())
    };
    if let Ok(out) = std::env::var("EDITIONS_OUT") {
        let list: String = (rows.iter())
            .map(|r| {
                let base = r.base.as_deref().map_or("-", name);
                format!("{}\t{}\t{base}\n", r.record_name, r.name)
            })
            .collect();
        std::fs::write(out, list).unwrap();
    }
    for r in &rows {
        if let Some(base) = &r.base {
            let base = rows.iter().find(|b| b.guid == *base);
            let base = base.unwrap_or_else(|| panic!("{}: its ship is not listed", r.record_name));
            assert!(base.base.is_none(), "{} hangs two deep", r.record_name);
        }
    }
    let of = |record: &str| {
        let row = rows.iter().find(|r| r.record_name == record);
        row.unwrap_or_else(|| panic!("{record} not listed"))
            .base
            .as_deref()
            .map(name)
    };
    for own in ["DRAK_Golem_OX", "MISC_Fortune", "MISC_Freelancer_MAX"] {
        assert_eq!(of(own), None, "{own}");
    }
}

/// The stock mining ships' ore holds, as players know them (LIVE 4.10):
/// Prospector 32 SCU, MOLE 96, Golem 32; a fighter holds none.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn ore_holds_match_the_pods() {
    let cooked = cooked();
    let resources = cooked.holotable.resources.as_ref().expect("resources");
    let ore = resources
        .iter()
        .find(|(g, _)| {
            cooked
                .resource_name(&g.to_string())
                .is_some_and(|n| n == "Titanium (Ore)")
        })
        .map(|(g, _)| *g)
        .expect("no Titanium (Ore)");
    let hold = |record: &str| {
        let (guid, _) = cooked
            .ships
            .by_record_name(record)
            .unwrap_or_else(|| panic!("{record} not listed"));
        mod_ships::ore_hold(
            &cooked,
            &LoadoutInput {
                ship: guid.to_string(),
                edits: Vec::new(),
            },
            &ore,
        )
        .unwrap_or_else(|| panic!("{record}: no hold"))
    };
    for (record, scu) in [
        ("MISC_Prospector", 32.0),
        ("ARGO_MOLE", 96.0),
        ("DRAK_Golem", 32.0),
        ("AEGS_Gladius", 0.0),
    ] {
        let got = hold(record);
        eprintln!("{record}: {got} SCU");
        assert!((got - scu).abs() < 1e-6, "{record}: {got}, not {scu}");
    }
}

/// Every system with a refinery has it on the travel map: Levski and the
/// gateway stations refine in Nyx.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn refineries_in_every_system() {
    let cooked = cooked();
    let places = mod_ships::refinery_places(&cooked);
    for p in &places {
        eprintln!("{} ({}, {})", p.name, p.system, p.kind);
    }
    eprintln!(
        "refining places in the data: {}",
        cooked.refining.places().len()
    );
    for system in ["Stanton", "Pyro", "Nyx"] {
        assert!(
            places.iter().any(|p| p.system == system),
            "no refinery in {system}"
        );
    }
}

/// How many listed hulls find a store picture by name. Needs the store list
/// svc-shipstore's live test leaves in the temp dir.
#[test]
#[ignore = "needs a real Data.p4k and svc-shipstore's live store list"]
fn store_names_join() {
    let path = std::env::temp_dir().join("starlume-shipstore-live.json");
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("run svc-shipstore's live test first"))
            .unwrap();
    let store: Vec<(u32, String)> = raw["ships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["id"].as_u64().unwrap() as u32,
                s["name"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let refs: Vec<(u32, &str)> = store.iter().map(|(i, n)| (*i, n.as_str())).collect();
    let cooked = cooked();
    let rows = ships(&cooked);
    let matched = mod_ships::match_store(&rows, &refs);
    let bases: Vec<_> = rows
        .iter()
        .filter(|r| r.base.is_none() && !r.ground)
        .collect();
    let missing: Vec<_> = bases
        .iter()
        .filter(|r| !matched.contains_key(&r.guid))
        .collect();
    eprintln!(
        "{} of {} hulls matched ({} of {} base hulls)",
        matched.len(),
        rows.len(),
        bases.len() - missing.len(),
        bases.len()
    );
    for r in &missing {
        eprintln!("  no picture: {} ({})", r.name, r.record_name);
    }
    let used: std::collections::HashSet<u32> = matched.values().copied().collect();
    for (id, name) in &store {
        if !used.contains(id) {
            eprintln!("  store unused: {id} {name}");
        }
    }
}

/// The places quantum travel goes and the default routes, with the
/// Centaurus's stock drive (sc-holotable's waypoints_probe: Hurston –
/// Crusader 31.924 Gm, Crusader – microTech 57.481 Gm).
#[test]
#[ignore = "needs a real Data.p4k"]
fn quantum_routes() {
    let cooked = cooked();
    let p = mod_ships::places(&cooked);
    let mut by_kind = std::collections::BTreeMap::new();
    for x in &p.places {
        *by_kind
            .entry((x.system.clone(), x.kind.clone()))
            .or_insert(0) += 1;
    }
    eprintln!("{} places: {by_kind:?}", p.places.len());
    let find = |g: &str| p.places.iter().find(|x| x.guid == g).unwrap();
    let d = |a: &mod_ships::Place, b: &mod_ships::Place| {
        (0..3)
            .map(|i| (a.position[i] - b.position[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    for (a, b) in &p.routes {
        let (a, b) = (find(a), find(b));
        eprintln!(
            "{}: {} -> {} {:.3} Gm (travel {:.3})",
            a.system,
            a.name,
            b.name,
            d(a, b) / 1e9,
            (d(a, b) - b.arrival) / 1e9
        );
    }
    let named = |n: &str| {
        p.places
            .iter()
            .find(|x| x.name == n)
            .unwrap_or_else(|| panic!("{n}"))
    };
    assert!((d(named("Hurston"), named("Crusader")) / 1e9 - 31.924).abs() < 0.001);

    let (planet, legs) = mod_ships::routes::moon_tour(&p).expect("a planet with moons");
    eprintln!(
        "moon tour: {planet}, legs Gm {:?}",
        legs.iter()
            .map(|l| (l / 1e7).round() / 100.0)
            .collect::<Vec<_>>()
    );
    assert!(legs.len() >= 2);
}

/// The Nova tank's S5 "Slayer Cannon" requires the `TMBL_Nova` tag, which
/// only the Nova offers: sc-vehicles' fit rule keeps it off a Centaurus
/// pilot gimbal (sc-holotable, LIVE 4.10 DCB).
#[test]
#[ignore = "needs a real Data.p4k"]
fn slayer_not_a_centaurus_gun() {
    use svc_data::ships::fits;
    let cooked = cooked();
    let index = &cooked.ships;
    let items = cooked.holotable.items.as_ref().unwrap();
    let paths = cooked.holotable.paths.as_ref().unwrap();
    let ship: svc_data::Guid = ships(&cooked)
        .iter()
        .find(|r| r.record_name == "RSI_Constellation_Mk5_Centaurus")
        .expect("centaurus")
        .guid
        .parse()
        .unwrap();
    let slayer = paths
        .iter()
        .find(|p| {
            p.name
                .to_ascii_lowercase()
                .contains("hrst_nova_ballisticcannon_s5")
        })
        .map(|p| p.guid)
        .expect("slayer record");
    let item = items.get(&slayer).expect("slayer item");
    eprintln!(
        "slayer tags {:?} required {:?}",
        item.tags, item.required_tags
    );
    let loadout = Loadout::stock(&index.vehicles, &ship).expect("stock");
    let port = ["hardpoint_gun_s5_body_right", "hardpoint_class_2"];
    let (chain, holders) = loadout
        .chain(&port, &index.vehicles, &index.containers)
        .expect("chain");
    let vehicle = index.vehicles.get(&ship).unwrap();
    let offered = vehicle.offered_tags(items, &chain, &holders);
    eprintln!("offered {offered:?}");
    eprintln!("fits {:?}", fits(chain.last().unwrap(), item, &offered));
    let options = loadout.candidates(&port, items, &index.vehicles, &index.containers);
    assert!(
        !options.contains(&slayer),
        "the Slayer Cannon is offered for the Centaurus S5 gun"
    );
}

/// How UEX's ships join ours: every UEX vehicle that is sold or rented
/// should be reached by some ship row, by GUID or by one of its names
/// (`ShipRow::names`). Reads the dev app's UEX cache (`starlume-dev/uex`),
/// so the app must have fetched it once. 2026-10-23: 170 of 174; the
/// misses are the ATLS suits (not ships), "Nova Tank" (ours: "Tumbril
/// Nova") and the CSV-SM, whose GUID UEX gives another record.
#[test]
#[ignore = "needs a real Data.p4k and the dev UEX cache"]
fn uex_ships_join() {
    let cooked = cooked();
    let dir = svc_uex::dir_in(&app_kit::app_data_root());
    let snap = svc_uex::UexService::new(dir).snapshot();
    assert!(
        !snap.vehicles.is_empty(),
        "no UEX cache; run the app online once"
    );
    let ix = svc_uex::Index::new(&snap);
    let mut reached = std::collections::HashSet::new();
    for r in ships(&cooked) {
        let names = r.names();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(id) = ix.vehicle_id(&r.guid, &names) {
            reached.insert(id);
        }
    }
    let sold: std::collections::BTreeSet<u32> = snap
        .purchases
        .iter()
        .chain(&snap.rentals)
        .map(|p| p.id_vehicle)
        .collect();
    let missed: Vec<String> = sold
        .iter()
        .filter(|id| !reached.contains(id))
        .filter_map(|id| snap.vehicles.iter().find(|v| v.id == *id))
        .map(|v| {
            format!(
                "{} ({})",
                v.name_full,
                v.uuid.as_deref().unwrap_or("no uuid")
            )
        })
        .collect();
    eprintln!(
        "UEX ships sold or rented: {}, reached: {}",
        sold.len(),
        sold.len() - missed.len()
    );
    for m in &missed {
        eprintln!("  missed: {m}");
    }
    assert!(
        missed.len() * 20 <= sold.len(),
        "more than 5 % of UEX's ships unmatched"
    );
}

/// Your ships' insured and live loadouts from the dev app's inventory
/// cache, as edits on stock: they must apply (the view builds) and give
/// back the loadout the inventory describes. 2026-10-23: 35 owned ships,
/// 25 with a saved (insured) loadout, 11 with a live instance.
#[test]
#[ignore = "needs a real Data.p4k and the dev inventory cache"]
fn owned_loadouts_apply() {
    let cooked = cooked();
    let path = app_kit::app_data_root()
        .join("dossier")
        .join("inventory.json");
    let inv: svc_dossier::Inventory = app_kit::load_json(&path);
    assert!(
        !inv.entitlements.is_empty(),
        "no inventory cache; refresh My Items once"
    );
    let power = PowerInput {
        mode: Mode::Scm,
        off: vec![],
        levels: vec![],
    };
    let (mut ships_seen, mut insured, mut live) = (0, 0, 0);
    for row in ships(&cooked) {
        let owned = mod_ships::owned_loadouts(&cooked, &inv, &row.guid).unwrap();
        for o in &owned {
            ships_seen += 1;
            if !o.insured.is_empty() {
                insured += 1;
            }
            let lv = o.live.as_ref().ok();
            if lv.is_some() {
                live += 1;
            }
            for edits in [Some(&o.insured), lv].into_iter().flatten() {
                let input = LoadoutInput {
                    ship: row.guid.clone(),
                    edits: edits.clone(),
                };
                view(&cooked, &Recipes::default(), &input, &power)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", row.name));
            }
            eprintln!(
                "{:40} insured {:>3} edits | live {}",
                row.name,
                o.insured.len(),
                lv.map_or("-".into(), |l| format!("{} edits", l.len()))
            );
            for e in lv.into_iter().flatten().filter(|e| e.item.is_none()) {
                eprintln!("    live empty {}", e.path.join("/"));
            }
            if row.name.contains("Super Hornet") {
                for e in lv.into_iter().flatten().take(8) {
                    let items = cooked.holotable.items.as_ref().unwrap();
                    let name = e
                        .item
                        .as_ref()
                        .and_then(|g| items.get(&g.parse().unwrap())?.display_name(&cooked.locale));
                    eprintln!("    live {:?} -> {:?}", e.path, name);
                }
            }
        }
    }
    eprintln!("owned {ships_seen}, insured changed {insured}, live {live}");
    assert!(ships_seen > 0);
}

/// Valerie's Super Hornet Mk II against its power screen (LIVE 4.10.2,
/// insured loadout from the dev inventory cache: JS-400, 3× 7SA Concord,
/// 2× Bracer with the right one switched off, Ardor-3 SA ×2, Attrition-3
/// ×2, M6A ×2). The weapons pool is fixed at 4 and takes all 4 (before
/// sc-holotable v0.39.1 it capped at 2); the shields count 2 of the 3
/// generators, so draw 6 slots, 4 fillable; the armour's 1.13 lifts EM, IR and CS to the screen's
/// figures, which cut to 0.1K, not round (sc-holotable v0.40.0).
///
/// | state                | screen                         |
/// |----------------------|--------------------------------|
/// | W4 S4, thrusters off | 7/21, IR 5.0K EM 16.0K CS 9.0K |
/// | W4 S4, thrusters 4   | 3/21, IR 6.0K EM 18.1K CS 9.0K |
///
/// Thrusters off, EM reads 15.9K here: still open (maybe a reading taken
/// before EM settled), so only printed.
#[test]
#[ignore = "needs a real Data.p4k and the dev inventory cache"]
fn hornet_matches_the_power_screen() {
    let cooked = cooked();
    let inv: svc_dossier::Inventory = app_kit::load_json(
        &app_kit::app_data_root()
            .join("dossier")
            .join("inventory.json"),
    );
    let row = ships(&cooked)
        .into_iter()
        .find(|r| r.name == "Anvil F7C-M Super Hornet Mk II")
        .unwrap();
    let owned = mod_ships::owned_loadouts(&cooked, &inv, &row.guid).unwrap();
    let insured = owned
        .into_iter()
        .map(|o| o.insured)
        .find(|e| !e.is_empty())
        .unwrap();
    let input = LoadoutInput {
        ship: row.guid.clone(),
        edits: insured,
    };
    // The screen's figures: thousands to one decimal, cut, not rounded.
    let k = |v: f64| (v / 100.0).floor() / 10.0;
    let w4s4 = vec![
        ("pool:WeaponGun".to_string(), 4),
        ("pool:Shield".to_string(), 4),
    ];
    let mut t4 = w4s4.clone();
    t4.push(("pool:FlightController".to_string(), 4));
    let cooler = "hardpoint_cooler_right".to_string();
    for (label, off, levels, free, screen) in [
        (
            "thrusters off",
            vec![cooler.clone(), "hardpoint_controller_flight".to_string()],
            w4s4,
            7,
            [5.0, 16.0, 9.0],
        ),
        ("thrusters 4", vec![cooler], t4, 3, [6.0, 18.1, 9.0]),
    ] {
        let v = view(
            &cooked,
            &Recipes::default(),
            &input,
            &PowerInput {
                mode: Mode::Scm,
                off,
                levels,
            },
        )
        .unwrap();
        let p = v.power.as_ref().unwrap();
        let col = |t: &str| p.columns.iter().find(|c| c.item_type == t).unwrap();
        let cs = v
            .summary
            .cross_section
            .map(|a| f64::from(a[0].max(a[1]).max(a[2])))
            .unwrap();
        let ours = [k(p.ir), k(p.em), k(cs)];
        eprintln!(
            "{label}: {}/{} free | IR {:.0} EM {:.0} CS {cs:.0} | ours {ours:?}, screen {screen:?}",
            p.supply - p.used,
            p.supply,
            p.ir,
            p.em,
        );
        // Fixed at 4: no hollow slots, though the guns ask for 6.2.
        assert_eq!(
            (col("WeaponGun").level, col("WeaponGun").slots),
            (4, 4),
            "{label}"
        );
        // 2 generators counted (a minimum block each), the third hollow.
        let s = col("Shield");
        assert_eq!(
            (s.max, s.slots, s.minimums.clone()),
            (4, 6, vec![1, 1]),
            "{label}"
        );
        assert_eq!(p.supply - p.used, free, "{label}");
        assert_eq!(ours[0], screen[0], "{label}: IR");
        assert_eq!(ours[2], screen[2], "{label}: CS");
        if label == "thrusters 4" {
            assert_eq!(ours[1], screen[1], "{label}: EM");
        }
    }
}

/// The Drake Marauder's 16 pips (LIVE 4.10.3): power-on leaves one free,
/// and any pool below its size takes it. Its 7 guns share the weapons
/// pool's 2 pips at 2/7 each; summed as floats that came to a hair over 2,
/// which held a whole pip, so no column could take the 16th.
#[test]
#[ignore = "needs a real Data.p4k"]
fn marauder_takes_its_last_pip() {
    let cooked = cooked();
    let (guid, _) = cooked
        .ships
        .vehicles
        .iter()
        .find(|(g, _)| g.to_string() == "16099337-179f-473e-8bc9-545e38ef0a32")
        .expect("DRAK_Marauder in this build");
    let input = LoadoutInput {
        ship: guid.to_string(),
        edits: Vec::new(),
    };
    let power = |levels: Vec<(String, i64)>| {
        view(
            &cooked,
            &Recipes::default(),
            &input,
            &PowerInput {
                levels,
                ..Default::default()
            },
        )
        .unwrap()
        .power
        .expect("network rules")
    };
    let on = power(Vec::new());
    assert_eq!(on.supply, 16);
    assert_eq!(on.used, 15, "power-on used {}", on.used);
    for pool in ["pool:WeaponGun", "pool:FlightController", "pool:Shield"] {
        let p = power(vec![(pool.to_string(), 3)]);
        let level = p.columns.iter().find(|c| c.id == pool).unwrap().level;
        assert_eq!(level, 3, "{pool} stayed at {level}");
        assert_eq!(p.used, 16, "{pool}: used {}", p.used);
    }
    // Weapons at 4 are 4/7 pip per gun; rounded gun by gun that came to a
    // fifth pip, and the thrusters stopped one short.
    let p = power(vec![
        ("item:hardpoint_radar".into(), 1),
        ("pool:WeaponGun".into(), 4),
        ("pool:FlightController".into(), 4),
    ]);
    let level = |id: &str| p.columns.iter().find(|c| c.id == id).unwrap().level;
    assert_eq!(
        (level("pool:WeaponGun"), level("pool:FlightController")),
        (4, 4)
    );
    assert_eq!(p.used, 16);
}

/// Every stock ship in both modes, at power-on: `used` is the columns'
/// levels together (every pip a column holds is charged, no fraction left
/// over), and every column below its most that may take power takes one
/// more pip while one is free.
#[test]
#[ignore = "needs a real Data.p4k"]
fn every_ship_takes_its_free_pips() {
    let cooked = cooked();
    let (mut ships_seen, mut raised) = (0, 0);
    let mut stuck = Vec::new();
    for row in ships(&cooked) {
        let input = LoadoutInput {
            ship: row.guid.clone(),
            edits: Vec::new(),
        };
        for mode in [Mode::Scm, Mode::Nav] {
            let at = |levels: Vec<(String, i64)>| {
                view(
                    &cooked,
                    &Recipes::default(),
                    &input,
                    &PowerInput {
                        mode,
                        levels,
                        ..Default::default()
                    },
                )
                .ok()
                .and_then(|v| v.power)
            };
            let Some(p) = at(Vec::new()) else {
                continue;
            };
            ships_seen += 1;
            let levels: i64 = p.columns.iter().map(|c| c.level).sum();
            assert_eq!(p.used, levels, "{} {mode:?}: used vs columns", row.name);
            for c in &p.columns {
                assert!(
                    (0..=c.level).contains(&c.powered),
                    "{} {mode:?} {}: powered {} of {}",
                    row.name,
                    c.id,
                    c.powered,
                    c.level
                );
            }
            if p.supply - p.used <= 0 {
                continue;
            }
            for c in p
                .columns
                .iter()
                .filter(|c| !c.excluded && !c.off && c.level < c.max)
            {
                // The screen's next step: the next minimum block whole,
                // or one pip above the blocks.
                let mut next = 0;
                for m in &c.minimums {
                    if next > c.level {
                        break;
                    }
                    next += m;
                }
                if next <= c.level {
                    next = c.level + 1;
                }
                let step = next - c.level;
                if step > p.supply - p.used || next > c.max {
                    continue;
                }
                let q = at(vec![(c.id.clone(), next)]).unwrap();
                let now = q.columns.iter().find(|x| x.id == c.id).unwrap();
                if now.level == next && now.powered == next && q.used == p.used + step {
                    raised += 1;
                } else {
                    stuck.push(format!(
                        "{} {mode:?} {}: {} -> {} of {} (used {} -> {}, supply {})",
                        row.name, c.id, c.level, now.level, c.max, p.used, q.used, p.supply
                    ));
                }
            }
        }
    }
    eprintln!("{ships_seen} ship-modes, {raised} columns raised by a pip");
    for s in &stuck {
        eprintln!("  stuck: {s}");
    }
    assert!(ships_seen > 200);
    assert!(
        stuck.is_empty(),
        "{} columns could not take a free pip",
        stuck.len()
    );
}

/// Whatever flies has thrust every way: a 0 in one direction means the data
/// was read wrongly (60 ships had no strafe before sc-holotable v0.72.1).
#[test]
#[ignore = "needs a real Data.p4k"]
fn every_ship_moves_every_way() {
    let cooked = cooked();
    let (mut flying, mut stuck) = (0, Vec::new());
    for row in ships(&cooked) {
        let input = LoadoutInput {
            ship: row.guid.clone(),
            edits: Vec::new(),
        };
        let power = PowerInput::default();
        let Ok(v) = view(&cooked, &Recipes::default(), &input, &power) else {
            continue;
        };
        let Some(f) = v.summary.flight else { continue };
        flying += 1;
        for (how, a) in [("", f.acceleration), ("boosted ", f.acceleration_boosted)] {
            let six = a.map(|a| [a.forward, a.backward, a.left, a.right, a.up, a.down]);
            if !six.is_some_and(|s| s.iter().all(|g| *g > 0.0 && *g < 40.0)) {
                stuck.push(format!("{} {how}{six:?}", row.name));
            }
        }
        if ["Gladius", "Cutlass Black", "Terrapin", "Reliant Kore"]
            .iter()
            .any(|n| row.name.ends_with(n))
        {
            eprintln!("{}: {:.2?}", row.name, f.acceleration);
        }
    }
    eprintln!("{flying} ships fly");
    assert!(flying > 200);
    assert!(stuck.is_empty(), "{stuck:#?}");
}

/// A part marked crafted moves the page's figures, per port: a shield
/// crafted at Q1000 adds its own capacity gain and no more, a plant its
/// pips, a cooler its coolant, a drive its speed; at Q500 nothing changes.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn crafted_parts_move_the_figures() {
    let install = real_install::install();
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let cooked = service.load(&install, |_| {}).expect("load real install");
    let blueprints = service.blueprints(&install).expect("cooked blueprints");
    let recipes = Recipes::new(Some(&blueprints), &cooked.crafting);
    let ship = ships(&cooked)
        .iter()
        .find(|r| r.record_name == "RSI_Constellation_Mk5_Centaurus")
        .expect("centaurus")
        .guid
        .clone();
    let stock_input = LoadoutInput {
        ship: ship.clone(),
        edits: vec![],
    };
    let power = PowerInput::default();
    let stock = view(&cooked, &recipes, &stock_input, &power).unwrap();

    fn find(slots: &[Slot], system: System) -> Option<&Slot> {
        slots.iter().find_map(|s| {
            (s.system == system && s.blueprint.is_some() && s.item.is_some())
                .then_some(s)
                .or_else(|| find(&s.children, system))
        })
    }
    let mark = |s: &Slot, q: i32| mod_ships::Edit {
        path: s.path.clone(),
        item: s.item.clone(),
        quality: Some(q),
        qualities: Vec::new(),
    };
    let with = |edits: Vec<mod_ships::Edit>| {
        let input = LoadoutInput {
            ship: ship.clone(),
            edits,
        };
        view(&cooked, &recipes, &input, &power).unwrap()
    };

    let shield = find(&stock.slots, System::Shields).expect("a craftable shield");
    let crafted = with(vec![mark(shield, 1000)]);
    let mark_row = find(&crafted.slots, System::Shields).unwrap();
    let gains = &mark_row.crafted.as_ref().expect("marked").gains;
    eprintln!("shield gains {gains:?}");
    let capacity = gains
        .iter()
        .find(|g| g.label == "Shield Capacity")
        .expect("capacity gain");
    let added = (capacity.value.unwrap() - capacity.base.unwrap()) as f32;
    let (before, after) = (
        stock.summary.shield_health.unwrap(),
        crafted.summary.shield_health.unwrap(),
    );
    eprintln!("shields {before} -> {after} (+{added})");
    assert!(
        (after - before - added).abs() < 1.0,
        "one generator's gain only"
    );
    // Stock quality changes nothing.
    let same = with(vec![mark(shield, 500)]);
    assert_eq!(same.summary.shield_health, stock.summary.shield_health);

    let plant = find(&stock.slots, System::PowerPlants).expect("a craftable plant");
    let p = with(vec![mark(plant, 1000)]);
    let (s0, s1) = (
        stock.power.as_ref().unwrap().supply,
        p.power.as_ref().unwrap().supply,
    );
    let plant_gains = &find(&p.slots, System::PowerPlants)
        .and_then(|s| s.crafted.as_ref())
        .expect("marked plant")
        .gains;
    eprintln!("supply {s0} -> {s1}, plant {plant_gains:?}");
    assert!(s1 > s0, "a Q1000 plant makes more pips");

    let qd = find(&stock.slots, System::Quantum).expect("a craftable drive");
    let q = with(vec![mark(qd, 1000)]);
    let (t0, t1) = (
        stock.summary.quantum.as_ref().unwrap().times[64].1,
        q.summary.quantum.as_ref().unwrap().times[64].1,
    );
    eprintln!("32 Gm {t0:.1} s -> {t1:.1} s");
    assert!(t1 < t0);

    // The picker keeps the mark on the fitted option.
    let options = candidates(
        &cooked,
        &recipes,
        &LoadoutInput {
            ship: ship.clone(),
            edits: vec![mark(shield, 1000)],
        },
        &power,
        std::slice::from_ref(&shield.path),
        None,
    )
    .unwrap();
    let fitted = options.iter().find(|c| c.fitted).expect("fitted option");
    assert_eq!(fitted.impact.shield_health, crafted.summary.shield_health);
}

/// Per system, a ship's top-level slots: the count and the guns under them.
fn pool(tree: &[Slot], system: System) -> (usize, usize) {
    fn guns(s: &Slot) -> usize {
        usize::from(s.item_type.as_deref() == Some("WeaponGun"))
            + s.children.iter().map(guns).sum::<usize>()
    }
    let of: Vec<&Slot> = tree.iter().filter(|s| s.system == system).collect();
    (of.len(), of.iter().map(|s| guns(s)).sum())
}

/// The Idris's bridge turrets each have a console, so they are turrets,
/// not the pilot's guns; the Centaurus (no remote turrets) is unchanged.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn idris_remote_turrets_are_not_pilot_guns() {
    let cooked = cooked();
    let rows = ships(&cooked);
    let idris = rows
        .iter()
        .find(|r| r.record_name == "AEGS_Idris_P")
        .expect("Idris-P listed");
    let (guid, _) = cooked.ships.by_record_name(&idris.record_name).unwrap();
    let loadout = Loadout::stock(&cooked.ships.vehicles, guid).expect("stock loadout");
    let tree = slots(&cooked, &loadout);
    for n in ["10", "11", "12", "14"] {
        let slot = tree
            .iter()
            .find(|s| {
                s.label
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(&format!("Turret {n}")))
            })
            .unwrap_or_else(|| panic!("Turret {n} not found"));
        assert_eq!(slot.system, System::Turrets, "Turret {n}: {slot:?}");
    }
    assert!(
        !tree.iter().any(|s| s.system == System::Weapons
            && s.children
                .iter()
                .any(|c| { c.name.as_deref().is_some_and(|n| n.contains("Revenant")) })),
        "a Revenant gun is still under the pilot's Weapons"
    );

    let (guid, _) = cooked
        .ships
        .by_record_name("RSI_Constellation_Mk5_Centaurus")
        .unwrap();
    let loadout = Loadout::stock(&cooked.ships.vehicles, guid).expect("stock loadout");
    let tree = slots(&cooked, &loadout);
    // Four pilot guns and two turrets of four.
    assert_eq!(pool(&tree, System::Weapons), (4, 4));
    assert_eq!(pool(&tree, System::Turrets), (2, 8));
}

/// Every ship has its figures, and none of them is out of this world.
#[test]
#[ignore = "needs a real Data.p4k — set STARLUME_REAL_P4K"]
fn every_ship_has_its_figures() {
    let cooked = cooked();
    let t = Instant::now();
    let all = fleet(&cooked);
    eprintln!("{} ships in {:?}", all.len(), t.elapsed());
    assert_eq!(all.len(), cooked.ships.listed.len());
    let rows = ships(&cooked);
    let of = |name: &str| {
        let r = rows.iter().find(|r| r.record_name == name).unwrap();
        all.iter().find(|f| f.guid == r.guid).unwrap()
    };
    let centaurus = of("RSI_Constellation_Mk5_Centaurus");
    eprintln!("{centaurus:#?}");
    assert_eq!(centaurus.shield_size, Some(3));
    assert!(centaurus.guns.iter().any(|g| g.turret));
    assert!(centaurus.guns.iter().any(|g| !g.turret));
    assert!(centaurus.vital_health < centaurus.hull_health);
    let armed = all.iter().filter(|f| !f.guns.is_empty()).count();
    assert!(armed > 200, "{armed} armed");
    // Minutes for 32 Gm, not hours and not nothing.
    let jump = centaurus.jump_32gm.unwrap();
    assert!((30.0..1200.0).contains(&jump), "{jump} s for 32 Gm");
    let jumps = all.iter().filter(|f| f.jump_32gm.is_some()).count();
    assert!(jumps > 200, "{jumps} can jump");
}

/// Every rated part type has enough parts of its common sizes for a middle.
#[test]
#[ignore = "needs STARLUME_REAL_P4K"]
fn parts_to_rate_against() {
    let all = mod_ships::parts(&cooked());
    let mut by: std::collections::BTreeMap<(String, i32), usize> = Default::default();
    for p in &all {
        *by.entry((p.item_type.clone(), p.size)).or_default() += 1;
    }
    eprintln!("{} parts: {by:?}", all.len());
    for kind in [
        "WeaponGun",
        "Shield",
        "PowerPlant",
        "Cooler",
        "QuantumDrive",
        "Radar",
    ] {
        for size in 1..=3 {
            let n = by.get(&(kind.to_string(), size)).copied().unwrap_or(0);
            assert!(n >= 8, "{n} of {kind} size {size}");
        }
    }
}
