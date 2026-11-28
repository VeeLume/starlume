//! Calibrate how the throttle readout's text is rendered: sweep the
//! game's Audimat Mono faces, em sizes, glow blur, width stretch and
//! letter spacing (em; the HUD's layout data gives LetterSpacing 2 at
//! 36 x 0.96 px, ~0.058 em) over frames of a recording, scored by the mean best match and by agreement
//! with a reference series (the prototype's series2.csv).
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_SCAN_BIN="$APPDATA/starlume/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example throttle_calib -- <video> <series2.csv>
//! ```

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use mod_mining::{Arc, Search, ThrottleLook, ThrottleReader, locate_panel};
use svc_capture::Frame;

fn main() {
    let mut args = std::env::args().skip(1);
    let video = args.next().expect("video");
    let reference = args.next().expect("series2.csv");
    let bin = std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN");
    assert_eq!(mod_mining::load_scan_data(Path::new(&bin)), Ok(true));
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let faces: Vec<_> = svc_capture::gfxfont::parse_fonts(&movie)
        .expect("fonts")
        .into_iter()
        .filter(|f| f.name == "Audimat Mono")
        .collect();
    let refs: Vec<(f32, i32)> = std::fs::read_to_string(&reference)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            (c[0].parse().unwrap(), c[2].parse().unwrap())
        })
        .collect();
    // Every 4th frame at 4 fps (one a second), with its arc reading.
    let mut ff = Command::new("ffmpeg")
        .args([
            "-v", "error", "-i", &video, "-vf", "fps=4", "-f", "rawvideo", "-pix_fmt", "rgba", "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut out = ff.stdout.take().unwrap();
    let mut buf = vec![0u8; 2560 * 1440 * 4];
    let (mut arc, mut k, mut frames) = (None::<Arc>, 0usize, Vec::new());
    while out.read_exact(&mut buf).is_ok() {
        let frame = Frame::from_rgba(2560, 1440, buf.clone()).unwrap();
        if arc.is_none()
            && let Some(spot) = locate_panel(&frame, Search::Upright)
        {
            arc = Arc::locate(&frame, &spot);
        }
        if let Some(a) = &arc
            && k % 4 == 0
            && let Some(r) = refs.iter().find(|r| (r.0 - k as f32 / 4.0).abs() < 0.01)
        {
            let bx = a.readout(a.charge(&frame).shift);
            frames.push((frame, bx, r.1));
        }
        k += 1;
    }
    let _ = ff.wait();
    let scale = arc.as_ref().unwrap().scale();
    println!("{} frames, arc scale {scale:.3}", frames.len());
    let mut results = Vec::new();
    // (face, spacing) pairs: each face as is and letter-spaced.
    let spaced: Vec<(usize, f32, svc_capture::gfxfont::Font)> = faces
        .iter()
        .enumerate()
        .flat_map(|(fi, f)| {
            [0.0f32, 0.04, 0.058, 0.07].map(|t| {
                let mut g = f.clone();
                for gl in g.glyphs.values_mut() {
                    gl.advance += t * 20480.0;
                }
                (fi, t, g)
            })
        })
        .collect();
    for (fi, track, face) in &spaced {
        let (fi, track) = (*fi, *track);
        for px in [28u32, 29, 30, 31, 32, 33] {
            for blur in [0.7f32] {
                for stretch in [1.0f32, 1.05, 1.1, 1.15] {
                    let look = ThrottleLook {
                        px: px as f32 * scale,
                        blur,
                        stretch,
                    };
                    let Some(rd) = ThrottleReader::with_look(face, look) else {
                        continue;
                    };
                    let (mut ok, mut sum) = (0, 0.0);
                    for (f, bx, want) in &frames {
                        if let Some(t) = rd.read(f, *bx) {
                            sum += t.score;
                            ok += (t.value as i32 == *want) as i32;
                        }
                    }
                    results.push((ok, sum / frames.len() as f32, fi, px, blur, stretch, track));
                }
            }
        }
    }
    results.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
    for r in results.iter().take(16) {
        println!(
            "agree {:3}  mean score {:.3}  face {} px {} blur {} stretch {} spacing {}",
            r.0, r.1, r.2, r.3, r.4, r.5, r.6
        );
    }
}
