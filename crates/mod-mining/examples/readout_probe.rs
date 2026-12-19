//! Replay the live reads of a recording of the overlay's mining layer
//! (`STARLUME_OVERLAY_RECORD=1`) through the arc and readout readers: the
//! charge, the HUD's mode and the throttle of every kept arc frame, beside
//! what the overlay read at the time. Prints how many frames gave a mode
//! and a throttle and whose charge moved; writes one JSON line per frame.
//!
//! The arcs are traced on the recording's scan frames at the panel spot
//! the overlay read then, so no scan data or catalog is needed, only the
//! game's fonts.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example readout_probe -- \
//!   "$APPDATA/starlume-dev/mining/recordings/<start>" probe.jsonl
//! ```
//!
//! `PROBE_DUMP=01132,01488` also writes those frames beside the output as
//! `dump_<frame>.png`, marked with what was read: the registered curve
//! (cyan), the fill's top (magenta), the readout's box (cyan) and the
//! label where it was found (green).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use mod_mining::{Arc, Charge, PanelSpot, THROTTLE_REF_PX, ThrottleReader};
use serde_json::{Value, json};
use svc_capture::Frame;

/// The overlay gives a throttle from this match up (THROTTLE_SCORE in
/// src-tauri/src/overlay_mining.rs).
const THROTTLE_SCORE: f32 = 0.6;
/// The shifts a recording made before 2026-12-09 copied its arc
/// rectangles for.
const OLD_REACH: (i32, i32) = (14, 8);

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

/// `frame` with the reading drawn on it.
fn marked(frame: &Frame, arc: &Arc, c: &Charge, label_at: Option<(f32, f32)>) -> image::RgbaImage {
    let mut img = frame.0.clone();
    let mut dot = |x: f32, y: f32, c: [u8; 4]| {
        let (x, y) = (x.round() as i32, y.round() as i32);
        if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
            img.put_pixel(x as u32, y as u32, image::Rgba(c));
        }
    };
    const CYAN: [u8; 4] = [0, 255, 255, 255];
    for p in 0..=400 {
        let (x, y) = arc.point(p as f32 / 400.0, c.shift);
        dot(x - 2.0, y, CYAN);
    }
    if let Some((x, y)) = c.at {
        for d in -12..=12 {
            dot(x + d as f32, y, [255, 0, 255, 255]);
        }
    }
    let (l, t, r, b) = arc.readout(c.shift);
    for x in l as i32..r as i32 {
        dot(x as f32, t, CYAN);
        dot(x as f32, b, CYAN);
    }
    if let Some((x, y)) = label_at {
        for d in 0..10 {
            dot(x + d as f32, y, [0, 255, 0, 255]);
            dot(x, y + d as f32, [0, 255, 0, 255]);
        }
    }
    img
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("recording folder"));
    let out_path = args.next().unwrap_or_else(|| "probe.jsonl".into());
    let p4k = PathBuf::from(std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K"));
    let movie = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONTS).expect("fonts_en.gfx");
    let font = mod_mining::readout_font(&movie).expect("the readout's font");
    let dump: Vec<String> = std::env::var("PROBE_DUMP")
        .map(|v| v.split(',').map(|s| format!("{s}.png")).collect())
        .unwrap_or_default();

    let lines =
        std::io::BufReader::new(std::fs::File::open(dir.join("reads.jsonl")).expect("reads.jsonl"));
    let mut out = std::fs::File::create(&out_path).expect("output");
    // The arcs traced on the scan frames so far, newest last, each with
    // its throttle reader once a live frame needs it.
    let mut traced: Vec<(Arc, Option<ThrottleReader>)> = Vec::new();
    let (mut frames, mut read, mut ms) = (0, 0, 0.0f32);
    let (mut fracture, mut extraction, mut unknown) = (0, 0, 0);
    let (mut throttle, mut throttle_was, mut charge_moved, mut unfit) = (0, 0, 0, 0);

    for line in lines.lines() {
        let rec: Value = serde_json::from_str(&line.expect("line")).expect("json");
        let Some(file) = rec["frame"].as_str() else {
            continue;
        };
        match rec["kind"].as_str() {
            // the arc, as the overlay traces it: on an upright panel
            Some("scan") => {
                if let Some(spot) = spot_of(&rec["reading"]["panel"]).filter(|s| s.angle == 0.0) {
                    let frame = Frame::open(&dir.join(file)).expect("frame");
                    if let Some(a) = Arc::locate(&frame, &spot) {
                        traced.push((a, None));
                    }
                }
            }
            Some("arc") => {
                frames += 1;
                let r: Vec<i32> = rec["region"]
                    .as_array()
                    .expect("region")
                    .iter()
                    .filter_map(|v| v.as_i64())
                    .map(|v| v as i32)
                    .collect();
                // the arc whose rectangle the recorded region is
                let at = |a: &Arc| {
                    [a.bounds(), a.bounds_within(OLD_REACH)]
                        .iter()
                        .any(|b| [b.x as i32, b.y as i32, b.w as i32, b.h as i32] == r[..4])
                };
                let Some(i) = traced.iter().rposition(|(a, _)| at(a)) else {
                    continue;
                };
                read += 1;
                let (a, reader) = &mut traced[i];
                let reader = reader.get_or_insert_with(|| {
                    ThrottleReader::new(&font, THROTTLE_REF_PX * a.scale()).expect("rendered")
                });
                let frame = Frame::open(&dir.join(file)).expect("frame");
                let local = a.translated(-r[0], -r[1]);
                let t = Instant::now();
                let c = local.charge(&frame);
                let hud = reader.read_hud(&frame, &local, c.shift);
                ms += t.elapsed().as_secs_f32() * 1000.0;

                let mode = if hud.mode.is_fracture() {
                    fracture += 1;
                    "fracture"
                } else if hud.mode.is_extraction() {
                    extraction += 1;
                    "extraction"
                } else {
                    unknown += 1;
                    "unknown"
                };
                throttle += usize::from(hud.throttle.is_some_and(|t| t.score >= THROTTLE_SCORE));
                let was = rec["throttle_raw"]["score"].as_f64().unwrap_or(-1.0) as f32;
                throttle_was += usize::from(was >= THROTTLE_SCORE);
                let charge_was = rec["charge"].as_f64().unwrap_or(-1.0) as f32;
                charge_moved += usize::from((c.share - charge_was).abs() > 0.01);
                unfit += usize::from(c.fit < 0.5);
                if dump.iter().any(|d| d == file) {
                    marked(&frame, &local, &c, hud.label_at)
                        .save(Path::new(&out_path).with_file_name(format!("dump_{file}")))
                        .expect("dump");
                }
                writeln!(
                    out,
                    "{}",
                    json!({
                        "frame": file, "mode": mode, "laser": hud.laser, "scu": hud.scu,
                        "label_at": hud.label_at,
                        "throttle": hud.throttle.map(|t| t.value),
                        "throttle_score": hud.throttle.map(|t| t.score),
                        "charge": c.share, "shift": [c.shift.0, c.shift.1], "fit": c.fit,
                        "arc_scale": a.scale(),
                        "was": { "charge": rec["charge"], "shift": rec["shift"],
                            "throttle": rec["throttle_raw"] },
                    })
                )
                .unwrap();
            }
            _ => {}
        }
    }
    println!("{frames} arc frames, {read} with their arc traced");
    println!("mode: {fracture} fracture, {extraction} extraction, {unknown} unknown");
    println!("throttle (match >= {THROTTLE_SCORE}): {throttle}, as recorded {throttle_was}");
    println!("charge more than a point off the recorded: {charge_moved}");
    println!("arc not under the curve (fit < 0.5): {unfit}");
    println!("{:.2} ms a frame", ms / read.max(1) as f32);
    println!("wrote {out_path}");
}
