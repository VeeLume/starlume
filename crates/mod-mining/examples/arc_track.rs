//! Follow the mining HUD's charge arc through a recording and compare the
//! charge with a reference series (the 2026-10-17 prototype's series2.csv:
//! t, charge %, throttle, score, margin, dx, dy at 4 frames a second).
//!
//! The arc is traced on the first frame where the scan panel is found (the
//! panel seeds it), then every frame is registered and its charge read.
//!
//! ```bash
//! STARLUME_SCAN_BIN="$APPDATA/starlume/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example arc_track -- \
//!   "D:\Recordings\Gaming\2026-10-17 03-57-57.mp4" \
//!   "D:\Recordings\Gaming\starlume-ocr\calib\copper-03-57-57\series2.csv"
//! ```

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use mod_mining::{Arc, Search, THROTTLE_REF_PX, ThrottleReader, locate_panel};
use svc_capture::Frame;

const W: u32 = 2560;
const H: u32 = 1440;

fn main() {
    let mut args = std::env::args().skip(1);
    let video = args.next().expect("video");
    let reference = args.next().expect("reference series2.csv");
    let fps: f32 = args.next().map_or(4.0, |s| s.parse().expect("fps"));
    let bin = std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN");
    assert_eq!(mod_mining::load_scan_data(Path::new(&bin)), Ok(true));

    // The throttle readout's font, from the install (STARLUME_REAL_P4K).
    let font = std::env::var("STARLUME_REAL_P4K").ok().map(|p4k| {
        let movie =
            svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
        mod_mining::readout_font(&movie).expect("Audimat Mono")
    });
    let mut reader: Option<ThrottleReader> = None;
    let (mut thr_ok, mut thr_n, mut thr_times) = (0, 0, Vec::new());
    let refs: Vec<(f32, f32, i32, i32, i32)> = std::fs::read_to_string(&reference)
        .expect("reference")
        .lines()
        .skip(1)
        .map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            (
                c[0].parse().unwrap(),
                c[1].parse().unwrap(),
                c[5].parse().unwrap(),
                c[6].parse().unwrap(),
                c[2].parse().unwrap(),
            )
        })
        .collect();

    let mut ff = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            &video,
            "-vf",
            &format!("fps={fps}"),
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

    let mut arc: Option<Arc> = None;
    let (mut k, mut diffs, mut shifts, mut times) = (0usize, Vec::new(), Vec::new(), Vec::new());
    let mut big = 0;
    while out.read_exact(&mut buf).is_ok() {
        let frame = Frame::from_rgba(W, H, buf.clone()).unwrap();
        if arc.is_none()
            && let Some(spot) = locate_panel(&frame, Search::Upright)
        {
            arc = Arc::locate(&frame, &spot);
            if let Some(a) = &arc {
                eprintln!(
                    "frame {k}: panel at ({:.0}, {:.0}) scale {:.3}; arc traced, rows {}..{}",
                    spot.x, spot.y, spot.scale, a.top, a.bottom
                );
            }
        }
        if let Some(a) = &arc
            && let Ok(dir) = std::env::var("STARLUME_ARC_CROPS")
            && k % 40 == 0
        {
            // the readout box and the arc's top half, for eyeballing
            let c = a.charge(&frame);
            let (l, t, r, b) = a.readout(c.shift);
            let crop = frame.crop(svc_capture::Rect {
                x: l as u32 - 20,
                y: t as u32 - 20,
                w: (r - l) as u32 + 40,
                h: (b - t) as u32 + 40,
            });
            std::fs::write(format!("{dir}/readout-{k:04}.png"), crop.to_png()).unwrap();
        }
        if let Some(a) = &arc {
            let t = Instant::now();
            let c = a.charge(&frame);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            let ts = k as f32 / fps;
            if let Some(r) = refs.iter().find(|r| (r.0 - ts).abs() < 0.01) {
                let d = c.share * 100.0 - r.1;
                if d.abs() > 3.0 {
                    big += 1;
                    if big <= 12 {
                        eprintln!("t {ts:6.2}: charge {:5.1} vs {:5.1}", c.share * 100.0, r.1);
                    }
                }
                diffs.push(d.abs());
                shifts.push(c.shift);
                if let Some(f) = &font {
                    let rd = reader.get_or_insert_with(|| {
                        ThrottleReader::new(f, THROTTLE_REF_PX * a.scale()).expect("rendered")
                    });
                    let t = Instant::now();
                    let th = rd.read(&frame, a.readout(c.shift));
                    thr_times.push(t.elapsed().as_secs_f64() * 1e3);
                    thr_n += 1;
                    if th.is_some_and(|th| th.value as i32 == r.4) {
                        thr_ok += 1;
                    } else if thr_n - thr_ok <= 10 {
                        eprintln!(
                            "t {ts:6.2}: throttle {:?} vs {}",
                            th.map(|t| (t.value, t.score, t.margin)),
                            r.4
                        );
                    }
                }
            }
        }
        k += 1;
    }
    let _ = ff.wait();
    let med = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
    };
    let mut d: Vec<f64> = diffs.iter().map(|&x| x as f64).collect();
    let within1 = d.iter().filter(|&&x| x <= 1.0).count();
    let within3 = d.iter().filter(|&&x| x <= 3.0).count();
    let n = d.len();
    println!(
        "{k} frames, {n} compared: |charge - reference| median {:.2} pts, within 1 pt {within1}, within 3 pts {within3}; a read {:.2} ms (median)",
        med(&mut d),
        med(&mut times)
    );
    let (mx, my) = shifts
        .iter()
        .fold((0, 0), |(a, b), s| (a.max(s.0.abs()), b.max(s.1.abs())));
    println!("shift range: |dx| up to {mx}, |dy| up to {my}");
    if thr_n > 0 {
        println!(
            "throttle: {thr_ok} of {thr_n} agree with the reference; a read {:.2} ms (median)",
            med(&mut thr_times)
        );
    }
}
