//! Ignored-by-default check against the 2026-10-17 recordings: the charge
//! arc, seeded from the scan panel and followed frame by frame, reads the
//! same charge as the prototype's series (tools/hud-ocr bar.py) did.
//!
//! Needs ffmpeg on PATH, the recordings and their reference series, and the
//! HUD reader's data:
//!
//! ```text
//! STARLUME_SCAN_BIN="$APPDATA/starlume/mining/scan.bin" \
//! STARLUME_RECORDINGS="D:\Recordings\Gaming" \
//!   cargo test -p mod-mining --release --test real_arc -- --ignored --nocapture
//! ```

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mod_mining::{Arc, Search, locate_panel};
use svc_capture::Frame;

const W: u32 = 2560;
const H: u32 = 1440;
const FPS: f32 = 4.0;

/// The |charge - reference| of every frame the reference covers, in points.
fn diffs(video: &Path, reference: &Path) -> Vec<f32> {
    let refs: Vec<(f32, f32)> = std::fs::read_to_string(reference)
        .expect("reference series")
        .lines()
        .skip(1)
        .map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            (c[0].parse().unwrap(), c[1].parse().unwrap())
        })
        .collect();
    let mut ff = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(video)
        .args([
            "-vf",
            &format!("fps={FPS}"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("ffmpeg on PATH");
    let mut out = ff.stdout.take().unwrap();
    let mut buf = vec![0u8; (W * H * 4) as usize];
    let (mut arc, mut k, mut d) = (None::<Arc>, 0usize, Vec::new());
    while out.read_exact(&mut buf).is_ok() {
        let frame = Frame::from_rgba(W, H, buf.clone()).unwrap();
        if arc.is_none()
            && let Some(spot) = locate_panel(&frame, Search::Upright)
        {
            arc = Arc::locate(&frame, &spot);
        }
        if let Some(a) = &arc {
            let t = k as f32 / FPS;
            if let Some(r) = refs.iter().find(|r| (r.0 - t).abs() < 0.01) {
                d.push((a.charge(&frame).share * 100.0 - r.1).abs());
            }
        }
        k += 1;
    }
    let _ = ff.wait();
    d
}

#[test]
#[ignore]
fn the_charge_matches_the_prototype_series() {
    let bin = std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN");
    assert_eq!(mod_mining::load_scan_data(Path::new(&bin)), Ok(true));
    let dir = PathBuf::from(std::env::var("STARLUME_RECORDINGS").expect("STARLUME_RECORDINGS"));
    for (video, calib) in [
        ("2026-10-17 03-57-57.mp4", "copper-03-57-57"),
        ("2026-10-17 04-04-06.mp4", "laranite-04-04-06"),
    ] {
        let d = diffs(
            &dir.join(video),
            &dir.join("starlume-ocr/calib")
                .join(calib)
                .join("series2.csv"),
        );
        let within = d.iter().filter(|&&x| x <= 1.0).count();
        println!("{video}: {} frames, {within} within 1 pt", d.len());
        assert!(
            d.len() > 200,
            "{video}: the arc was found on too few frames"
        );
        assert!(
            within * 100 >= d.len() * 98,
            "{video}: {within} of {} within 1 pt",
            d.len()
        );
    }
}
