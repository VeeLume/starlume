//! What the overlay's mining layer would show for each screenshot in a
//! folder: the panel as read and the solve against the captures' ship (a
//! Golem: Pitman, Focus III + Rieger-C3, no gadget), for design boards.
//! Only readings the layer accepts (every check confirmed) are written.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_SCAN_BIN="$APPDATA/starlume/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example overlay_cards -- "D:\Recordings\Gaming" cards.json
//! ```

use std::path::Path;

use mod_mining::{Catalog, LaserInput, LoadoutInput, NameSet, Search, read_scan_in, solve};
use svc_capture::Frame;
use svc_data::{DataService, InstallRef};

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().expect("screenshot folder");
    let out = args.next().unwrap_or_else(|| "cards.json".into());
    let bin = std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN");
    assert_eq!(mod_mining::load_scan_data(Path::new(&bin)), Ok(true));
    let p4k = std::path::PathBuf::from(std::env::var("STARLUME_REAL_P4K").unwrap());
    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.clone(),
        build_id: "real-test-build".into(),
        version: "real-test".into(),
    };
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let cooked = service.load(&install, |_| {}).expect("load real install");
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
    let movie = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONTS).expect("fonts");
    let font = svc_capture::gfxfont::find_font(&movie, "Blender Pro Bold").expect("font");
    let (locale, _) = svc_data::active_locale(&p4k, None).expect("locale");
    let names = NameSet::build(&font, &catalog, &locale);
    let laser = |n: &str| {
        catalog
            .lasers
            .iter()
            .find(|i| i.name.contains(n))
            .map(|i| i.id.clone())
            .expect(n)
    };
    let module = |n: &str| {
        catalog
            .modules
            .iter()
            .find(|m| m.name.contains(n))
            .map(|m| m.id.clone())
            .expect(n)
    };
    let loadout = LoadoutInput {
        lasers: vec![LaserInput {
            laser: laser("Pitman"),
            modules: vec![module("Focus III"), module("Rieger-C3")],
            owner: 0,
            who: None,
            crew: None,
            distance_m: None,
            off: false,
            quality: None,
        }],
        gadget: None,
        lead: None,
    };

    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .collect();
    files.sort();
    let mut cards = Vec::new();
    for path in files {
        let frame = Frame::open(&path).expect("image");
        let r = read_scan_in(&frame, &catalog, &names, Some(&loadout), Search::Full);
        let ok = r.unsure.is_empty()
            && r.mass.is_some()
            && !r.rows.is_empty()
            && r.rows
                .iter()
                .all(|w| w.percent.is_some() && (w.inert || w.element.is_some()));
        let key = path.file_stem().unwrap().to_string_lossy().to_string();
        let Some(rock) = r.rock().filter(|_| ok) else {
            eprintln!("{key}: not accepted");
            continue;
        };
        let report = solve(&catalog, &loadout, &rock, &[]);
        eprintln!(
            "{key}: {:?} {:?} solved {}",
            r.rock_name,
            r.mass,
            report.is_ok()
        );
        let names_of = |id: &str| {
            catalog
                .element_names
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.name.clone())
        };
        let rows: Vec<_> = r
            .rows
            .iter()
            .map(|w| {
                serde_json::json!({
                    "percent": w.percent, "inert": w.inert, "quality": w.quality,
                    "element": w.element.as_deref().and_then(names_of),
                })
            })
            .collect();
        cards.push(serde_json::json!({
            "file": key,
            "panel": r.panel,
            "rockName": r.rock_name,
            "mass": r.mass,
            "resistance": r.resistance,
            "instability": r.instability,
            "difficulty": r.difficulty,
            "rows": rows,
            "report": report.ok(),
            "gadgetNames": catalog.gadgets.iter().map(|g| (g.id.clone(), g.name.clone())).collect::<Vec<_>>(),
            "laserNames": catalog.lasers.iter().map(|g| (g.id.clone(), g.name.clone())).collect::<Vec<_>>(),
            "moduleNames": catalog.modules.iter().map(|g| (g.id.clone(), g.name.clone())).collect::<Vec<_>>(),
        }));
    }
    std::fs::write(&out, serde_json::to_string_pretty(&cards).unwrap()).expect("write");
    eprintln!("wrote {} cards to {out}", cards.len());
}
