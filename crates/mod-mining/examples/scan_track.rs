//! Time the overlay's way of reading the scan panel against the full
//! search, on every screenshot in a folder: the full search, the upright
//! search, and the search around a spot (the panel's own spot moved by a
//! head's worth, or the usual spot when the frame has no panel).
//!
//! `STARLUME_SCAN_JSONL=<file>` also writes one JSON line per screenshot:
//! every field of the full and the near reading, the spots, the timings, so
//! two runs (before and after a library change) can be diffed.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_SCAN_BIN="$APPDATA/starlume/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example scan_track -- "D:\Recordings\Gaming"
//! ```

use std::path::Path;
use std::time::Instant;

use mod_mining::{Catalog, NameSet, PanelSpot, Search, read_scan_in};
use svc_capture::Frame;
use svc_data::{DataService, InstallRef};

/// What the reading shows: the fields, the rows as read.
fn shown(r: &mod_mining::ScanReading) -> String {
    let rows: Vec<String> = r
        .rows
        .iter()
        .map(|w| {
            format!(
                "{:?} {:?} {:?} {:?}",
                w.percent, w.element, w.quality, w.inert
            )
        })
        .collect();
    format!(
        "{:?} {:?} {:?} {:?} {:?} | {}",
        r.rock_name,
        r.mass,
        r.resistance,
        r.instability,
        r.difficulty,
        rows.join(" / ")
    )
}

fn main() {
    let dir = std::env::args().nth(1).expect("screenshot folder");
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

    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .collect();
    files.sort();
    let usual = |f: &Frame| PanelSpot {
        x: 1880.0 * f.height() as f32 / 1440.0,
        y: 550.0 * f.height() as f32 / 1440.0,
        scale: f.height() as f32 / 1440.0,
        score: 0.0,
        parts: 0,
        angle: 0.0,
    };
    let mut jsonl = std::env::var_os("STARLUME_SCAN_JSONL")
        .map(|p| std::io::BufWriter::new(std::fs::File::create(p).expect("jsonl file")));
    let (mut agree, mut differ, mut lost, mut phantom) = (0, 0, 0, 0);
    let mut times = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for path in files {
        let frame = Frame::open(&path).expect("image");
        let key = path.file_stem().unwrap().to_string_lossy().to_string();
        let t = Instant::now();
        let full = read_scan_in(&frame, &catalog, &names, None, Search::Full);
        let tf = t.elapsed();
        let t = Instant::now();
        let _ = read_scan_in(&frame, &catalog, &names, None, Search::Upright);
        let tu = t.elapsed();
        let hint = match full.panel {
            Some(p) => PanelSpot {
                x: p.x + 50.0,
                y: p.y - 40.0,
                ..p
            },
            None => usual(&frame),
        };
        let t = Instant::now();
        let near = read_scan_in(&frame, &catalog, &names, None, Search::Near(hint));
        let tn = t.elapsed();
        if let Some(w) = jsonl.as_mut() {
            use std::io::Write;
            let line = serde_json::json!({
                "file": key, "full": full, "near": near,
                "ms": { "full": tf.as_millis(), "upright": tu.as_millis(), "near": tn.as_millis() },
            });
            writeln!(w, "{line}").expect("write jsonl");
        }
        let found = full.panel.is_some();
        times[if found { 0 } else { 2 }].push(tf.as_secs_f32());
        times[if found { 1 } else { 3 }].push(tn.as_secs_f32());
        match (found, near.panel.is_some()) {
            (true, true) if shown(&near) == shown(&full) => agree += 1,
            (true, true) => {
                differ += 1;
                eprintln!(
                    "{key}: near read differs:
  near {:?}
  full {:?}",
                    shown(&near),
                    shown(&full)
                );
            }
            (true, false) => {
                lost += 1;
                eprintln!("{key}: near search lost the panel");
            }
            (false, true) => {
                phantom += 1;
                eprintln!("{key}: near search found a panel the full one didn't");
            }
            _ => {}
        }
        eprintln!(
            "{key}: full {tf:.2?}  upright {tu:.2?}  near {tn:.2?}  panel {}",
            found
        );
    }
    let med = |v: &mut Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    println!(
        "panel: full {:.3}s near {:.3}s (median) | no panel: full {:.3}s near {:.3}s",
        med(&mut times[0]),
        med(&mut times[1]),
        med(&mut times[2]),
        med(&mut times[3])
    );
    println!("near vs full: {agree} agree, {differ} differ, {lost} lost, {phantom} phantom");
}
