//! Replay a recording of the overlay's mining layer (`STARLUME_OVERLAY_RECORD=1`,
//! src-tauri/src/overlay_record.rs) through the current reader: every
//! recorded scan frame read again with the same search and loadout, every
//! recorded arc region read again against the arc traced on the scan frame
//! before it. Prints mean / p50 / p90 per part and how many reads came out
//! as recorded; writes one JSON line per read, so two builds can be diffed
//! for identical reads.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example overlay_replay -- \
//!   "$APPDATA/starlume-dev/mining/recordings/<start>" replay.jsonl
//! ```
//!
//! `STARLUME_SCAN_BIN` reads with that scan.bin instead of the shipped one.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Instant;

use mod_mining::{
    Arc, Catalog, LoadoutInput, NameSet, PanelSpot, Search, THROTTLE_REF_PX, ThrottleReader,
    read_scan_timed,
};
use serde_json::{Value, json};
use svc_capture::Frame;
use svc_data::{DataService, InstallRef};

/// Times per part, ms.
#[derive(Default)]
struct Times(BTreeMap<String, Vec<f32>>);

impl Times {
    fn add(&mut self, part: &str, ms: f32) {
        self.0.entry(part.into()).or_default().push(ms);
    }

    fn print(&self) {
        println!(
            "{:<22} {:>6} {:>8} {:>8} {:>8}",
            "part", "n", "mean", "p50", "p90"
        );
        for (k, v) in &self.0 {
            let mut s = v.clone();
            s.sort_by(f32::total_cmp);
            let at = |q: f32| s[((s.len() - 1) as f32 * q).round() as usize];
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            println!(
                "{k:<22} {:>6} {mean:>8.2} {:>8.2} {:>8.2}",
                s.len(),
                at(0.5),
                at(0.9)
            );
        }
    }
}

/// The same reading: numbers compared as the f32 they were (JSON text
/// parses back a unit off in the last place).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            x.as_f64().map(|v| v as f32) == y.as_f64().map(|v| v as f32)
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

fn spot_of(v: &Value) -> Option<PanelSpot> {
    let f = |k: &str| v.get(k)?.as_f64().map(|x| x as f32);
    Some(PanelSpot {
        x: f("x")?,
        y: f("y")?,
        scale: f("scale")?,
        score: f("score")?,
        parts: v.get("parts")?.as_u64()? as u8,
        angle: f("angle")?,
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("recording folder"));
    let out_path = args.next().unwrap_or_else(|| "replay.jsonl".into());
    // no file there: the shipped scan.bin
    let bin = std::env::var("STARLUME_SCAN_BIN").unwrap_or_else(|_| "no/such/scan.bin".into());
    mod_mining::load_scan_data(Path::new(&bin)).expect("scan.bin");

    let p4k =
        std::path::PathBuf::from(std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K"));
    let install = InstallRef {
        channel_key: "real-test".into(),
        p4k_path: p4k.clone(),
        build_id: "real-test-build".into(),
        version: "real-test".into(),
    };
    let service = DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
    let cooked = service.load(&install, |_| {}).expect("load real install");
    let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
    let movie = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONTS).expect("fonts_en.gfx");
    let name_font = svc_capture::gfxfont::find_font(&movie, "Blender Pro Bold").expect("font");
    let (locale, _) = svc_data::active_locale(&p4k, None).expect("locale");
    let names = NameSet::build(&name_font, &catalog, &locale);
    let throttle_font = mod_mining::readout_font(&movie);

    let lines =
        std::io::BufReader::new(std::fs::File::open(dir.join("reads.jsonl")).expect("reads.jsonl"));
    let mut out = std::fs::File::create(&out_path).expect("output");
    let mut times = Times::default();
    let (mut scans, mut scans_same, mut arcs, mut arcs_same) = (0, 0, 0, 0);
    // The arcs traced on the scan frames so far, newest last: an arc read
    // uses the one whose rectangle is the recorded region (the overlay
    // traces anew only when the panel moves), with its throttle reader.
    let mut traced: Vec<(Arc, Option<ThrottleReader>)> = Vec::new();

    for line in lines.lines() {
        let rec: Value = serde_json::from_str(&line.expect("line")).expect("json");
        let Some(file) = rec["frame"].as_str() else {
            continue;
        };
        let frame = Frame::open(&dir.join(file)).expect("frame");
        match rec["kind"].as_str() {
            Some("scan") => {
                let search = match rec["search"].as_str() {
                    Some("near") => match spot_of(&rec["hint"]) {
                        Some(h) => Search::Near(h),
                        None => continue,
                    },
                    Some("upright") => Search::Upright,
                    _ => Search::Full,
                };
                let loadout: Option<LoadoutInput> =
                    serde_json::from_value(rec["loadout"].clone()).ok();
                let (reading, phases) =
                    read_scan_timed(&frame, &catalog, &names, loadout.as_ref(), search);
                times.add("scan total", phases.total_ms);
                times.add("scan features", phases.features_ms);
                times.add("scan vote", phases.vote_ms);
                times.add("scan refine", phases.refine_ms);
                times.add("scan tilt/crop", phases.tilt_ms);
                times.add("scan digits", phases.digits_ms);
                times.add("scan names", phases.names_ms);
                let now = serde_json::to_value(&reading).expect("json");
                scans += 1;
                let as_recorded = same(&now, &rec["reading"]);
                scans_same += usize::from(as_recorded);
                // The arc, as the overlay traces it: on an upright panel.
                if let Some(spot) = reading.panel.filter(|s| s.angle == 0.0) {
                    let t = Instant::now();
                    let arc = Arc::locate(&frame, &spot);
                    times.add("arc trace", t.elapsed().as_secs_f32() * 1000.0);
                    if let Some(a) = arc {
                        let reader = throttle_font
                            .as_ref()
                            .and_then(|f| ThrottleReader::new(f, THROTTLE_REF_PX * a.scale()));
                        traced.push((a, reader));
                    }
                }
                writeln!(out, "{}", json!({ "frame": file, "kind": "scan", "phases": phases, "reading": reading, "as_recorded": as_recorded })).unwrap();
            }
            Some("arc") => {
                let Some(region) = rec["region"].as_array() else {
                    continue;
                };
                let r: Vec<i32> = region
                    .iter()
                    .filter_map(|v| v.as_i64())
                    .map(|v| v as i32)
                    .collect();
                let at = |a: &Arc| {
                    // recordings up to 2026-12-09 hold the narrower rectangle
                    // of the sway alone
                    [a.bounds(), a.bounds_within((14, 8))]
                        .iter()
                        .any(|b| [b.x as i32, b.y as i32, b.w as i32, b.h as i32] == r[..4])
                };
                let Some((a, throttle)) =
                    traced.iter().rev().find(|(a, _)| at(a)).or(traced.last())
                else {
                    continue;
                };
                let local = a.translated(-r[0], -r[1]);
                let t = Instant::now();
                let c = local.charge(&frame);
                let th = throttle
                    .as_ref()
                    .and_then(|tr| tr.read_hud(&frame, &local, c.shift).throttle);
                times.add("arc read", t.elapsed().as_secs_f32() * 1000.0);
                let value = th.map(|t| t.value);
                let same = (c.share - rec["charge"].as_f64().unwrap_or(-1.0) as f32).abs() < 1e-4
                    && value.map(u64::from) == rec["throttle_raw"]["value"].as_u64();
                arcs += 1;
                arcs_same += usize::from(same);
                writeln!(out, "{}", json!({ "frame": file, "kind": "arc", "charge": c.share, "shift": [c.shift.0, c.shift.1], "throttle": value, "throttle_score": th.map(|t| t.score), "as_recorded": same })).unwrap();
            }
            _ => {}
        }
    }
    times.print();
    println!("scan reads as recorded: {scans_same} of {scans}");
    println!("arc reads as recorded: {arcs_same} of {arcs}");
    println!("wrote {out_path}");
}
