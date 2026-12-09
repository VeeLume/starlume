//! Ignored-by-default check against the 2026-12-09 playtest recording
//! (`STARLUME_OVERLAY_RECORD=1`, folder `2026-12-09_19-27-45`): every
//! sixth kept arc frame was labelled by eye (138 in fracture mode, 51 in
//! extraction mode, the readout legible on all of them), and the readers
//! must name no frame's mode wrongly, leave few unknown, and give the
//! throttle on nearly every fracture frame.
//!
//! Needs the recording and the game's fonts:
//!
//! ```text
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_OVERLAY_RECORDING="%APPDATA%\starlume-dev\mining\recordings\2026-12-09_19-27-45" \
//!   cargo test -p mod-mining --release --test real_readout -- --ignored --nocapture
//! ```

use std::io::BufRead;
use std::path::PathBuf;

use mod_mining::{Arc, PanelSpot, THROTTLE_REF_PX, ThrottleReader, readout_font};
use serde_json::Value;
use svc_capture::Frame;

/// The labelled frames in extraction mode, by frame number (the rest are
/// in fracture mode).
fn extraction(frame: u32) -> bool {
    (887..=950).contains(&frame) || (1265..=1283).contains(&frame) || frame >= 1463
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

#[test]
#[ignore]
fn the_readout_names_the_mode_and_reads_the_throttle() {
    let p4k = PathBuf::from(std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K"));
    let dir = PathBuf::from(
        std::env::var("STARLUME_OVERLAY_RECORDING").expect("STARLUME_OVERLAY_RECORDING"),
    );
    let movie = svc_data::read_p4k_file(&p4k, None, svc_data::HUD_FONTS).expect("fonts");
    let font = readout_font(&movie).expect("the readout's font");
    let lines =
        std::io::BufReader::new(std::fs::File::open(dir.join("reads.jsonl")).expect("reads.jsonl"));

    let mut traced: Vec<(Arc, Option<ThrottleReader>)> = Vec::new();
    let mut kept = 0usize;
    // labelled frames: (fracture, extraction) seen, named right, named
    // wrong, and fracture frames with a throttle
    let (mut seen, mut right, mut wrong, mut throttle) = ([0; 2], [0; 2], 0, 0);
    for line in lines.lines() {
        let rec: Value = serde_json::from_str(&line.expect("line")).expect("json");
        let Some(file) = rec["frame"].as_str() else {
            continue;
        };
        match rec["kind"].as_str() {
            Some("scan") => {
                if let Some(spot) = spot_of(&rec["reading"]["panel"]).filter(|s| s.angle == 0.0) {
                    let frame = Frame::open(&dir.join(file)).expect("frame");
                    if let Some(a) = Arc::locate(&frame, &spot) {
                        traced.push((a, None));
                    }
                }
            }
            Some("arc") => {
                kept += 1;
                let number: u32 = file[..5].parse().expect("frame number");
                // every sixth is labelled; 01132 is the frame the task named
                let labelled = (kept - 1).is_multiple_of(6);
                if !labelled && number != 1132 {
                    continue;
                }
                let r: Vec<i32> = rec["region"]
                    .as_array()
                    .expect("region")
                    .iter()
                    .filter_map(|v| v.as_i64())
                    .map(|v| v as i32)
                    .collect();
                // the recording copied its rectangles for shifts up to (14, 8)
                let at = |a: &Arc| {
                    let b = a.bounds_within((14, 8));
                    [b.x as i32, b.y as i32, b.w as i32, b.h as i32] == r[..4]
                };
                let i = traced
                    .iter()
                    .rposition(|(a, _)| at(a))
                    .unwrap_or_else(|| panic!("{file}: no traced arc has its region"));
                let (a, reader) = &mut traced[i];
                let reader = reader.get_or_insert_with(|| {
                    ThrottleReader::new(&font, THROTTLE_REF_PX * a.scale()).expect("rendered")
                });
                let frame = Frame::open(&dir.join(file)).expect("frame");
                let local = a.translated(-r[0], -r[1]);
                let c = local.charge(&frame);
                let hud = reader.read_hud(&frame, &local, c.shift);
                // "20% LASER" beside a well-charged arc, unread at the time
                if number == 1132 {
                    assert_eq!(hud.throttle.map(|t| t.value), Some(20), "{file}: {hud:?}");
                    assert!((c.share - 0.706).abs() < 0.01, "{file}: charge {}", c.share);
                }
                if !labelled {
                    continue;
                }
                let m = usize::from(extraction(number));
                seen[m] += 1;
                if [hud.mode.is_fracture(), hud.mode.is_extraction()][m] {
                    right[m] += 1;
                } else if hud.mode.is_fracture() || hud.mode.is_extraction() {
                    wrong += 1;
                    println!("{file}: named the other mode ({hud:?})");
                }
                if m == 0 && hud.throttle.is_some_and(|t| t.score >= 0.6) {
                    throttle += 1;
                }
                if m == 1 {
                    assert_eq!(hud.throttle, None, "{file}: a throttle in extraction mode");
                }
            }
            _ => {}
        }
    }
    println!(
        "fracture {} of {} named, extraction {} of {}, {wrong} wrong; throttle on {throttle} fracture frames",
        right[0], seen[0], right[1], seen[1]
    );
    assert_eq!(seen, [138, 51], "the labelled frames");
    assert_eq!(wrong, 0);
    // 3 fracture frames stay unknown: cut by the capture's edge, over a
    // bright planet, and blurred by a fast turn
    assert!(right[0] >= 134 && right[1] >= 50, "{right:?}");
    assert!(throttle >= 134, "throttle on {throttle} of 138");
}
