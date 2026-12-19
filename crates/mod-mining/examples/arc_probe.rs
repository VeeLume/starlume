//! Trace the charge arc on every scan frame of an overlay recording
//! (`STARLUME_OVERLAY_RECORD`) that found a panel: its size against the
//! panel's (about 1.0 for a whole trace) and its rectangle, or none.
//!
//! ```bash
//! cargo run -p mod-mining --release --example arc_probe -- <recording folder>
//! ```

use std::io::BufRead;

use mod_mining::{Arc, PanelSpot};
use serde_json::Value;
use svc_capture::Frame;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("recording folder"));
    let lines = std::io::BufReader::new(std::fs::File::open(dir.join("reads.jsonl")).unwrap());
    for line in lines.lines() {
        let rec: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let (Some(file), Some(p)) = (rec["frame"].as_str(), rec["reading"]["panel"].as_object())
        else {
            continue;
        };
        let f = |k: &str| p[k].as_f64().unwrap() as f32;
        let spot = PanelSpot {
            x: f("x"),
            y: f("y"),
            scale: f("scale"),
            score: f("score"),
            parts: p["parts"].as_u64().unwrap() as u8,
            angle: f("angle"),
        };
        let frame = Frame::open(&dir.join(file)).unwrap();
        match Arc::locate(&frame, &spot) {
            Some(a) => {
                let b = a.bounds();
                let p = |s: f32| a.point(s, (0, 0));
                let (lo, mid, hi) = (p(0.0), p(0.5), p(1.0));
                println!(
                    "{file}: arc scale {:.3} ratio {:.3} bounds {:?} panel ({:.0},{:.0}) \
                     ends ({:.0},{:.0})..({:.0},{:.0}) mid ({:.0},{:.0})",
                    a.scale(),
                    a.scale() / spot.scale,
                    (b.x, b.y, b.w, b.h),
                    spot.x,
                    spot.y,
                    lo.0,
                    lo.1,
                    hi.0,
                    hi.1,
                    mid.0,
                    mid.1
                );
            }
            None => println!("{file}: no arc"),
        }
    }
}
