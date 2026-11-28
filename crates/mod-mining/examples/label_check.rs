//! Which font draws the scan panel's fixed labels ("MASS:", "RESIST.:",
//! "INSTAB.:")? The HUD's layout data says Audimat Mono at 26 x 0.96 px
//! with LetterSpacing 2 under the Drake brand (Blender Pro Bold is the
//! values' font). For screenshots with a panel, score each label band's
//! ink against both faces over a grid of sizes and letter spacings and
//! print the mean best match per rendering.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example label_check -- shot.png...
//! ```

use std::path::Path;

use mod_mining::probe_bands;
use svc_capture::Frame;
use svc_capture::gfxfont::Font;
use svc_capture::vision::{Gray, Scorer, Template};

/// Font units per em in the game's fonts.
const EM: f32 = 20480.0;

/// The labels, and their bands (reference px from the MASS label's
/// top-left; generous, the template slides).
const LABELS: [(&str, (f32, f32, f32, f32)); 3] = [
    ("MASS:", (-6.0, -6.0, 110.0, 24.0)),
    ("RESIST.:", (-6.0, 22.0, 125.0, 52.0)),
    ("INSTAB.:", (-6.0, 50.0, 125.0, 80.0)),
];

fn render(font: &Font, text: &str, px: f32, track_em: f32) -> Gray {
    let mut f = font.clone();
    f.kerning.clear();
    for g in f.glyphs.values_mut() {
        g.advance += track_em * EM;
    }
    f.render(text, px, 1.0).blur(0.6).padded(1)
}

fn score(band: &Gray, t: &Gray) -> f32 {
    if t.w > band.w || t.h > band.h {
        return 0.0;
    }
    Template::new(t)
        .and_then(|t| Scorer::new(band).best(&t, 0..i64::MAX, 0..i64::MAX, 0.0))
        .map_or(0.0, |b| b.0.max(0.0))
}

fn main() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let all = svc_capture::gfxfont::parse_fonts(&movie).expect("fonts");
    let mut faces: Vec<(String, Font)> = Vec::new();
    for (i, f) in all.iter().filter(|f| f.name == "Audimat Mono").enumerate() {
        faces.push((format!("Audimat Mono #{i}"), f.clone()));
    }
    if let Some(f) = all.iter().find(|f| f.name == "Blender Pro Bold") {
        faces.push(("Blender Pro Bold".into(), f.clone()));
    }
    mod_mining::load_scan_data(Path::new("no-own-scan.bin")).expect("scan.bin");
    let bands: Vec<(f32, f32, f32, f32)> = LABELS.iter().map(|l| l.1).collect();
    let mut shots: Vec<Vec<Gray>> = Vec::new();
    for shot in std::env::args().skip(1) {
        let b = probe_bands(&Frame::open(Path::new(&shot)).expect("image"), &bands);
        if !b.is_empty() {
            shots.push(b);
        }
    }
    eprintln!("{} shots with a panel", shots.len());
    let mut rows = Vec::new();
    for (name, face) in &faces {
        for px in [18.0f32, 19.0, 20.0, 21.0, 21.8, 23.0, 24.0] {
            for track in [0.0f32, 0.04, 0.08, 0.12] {
                let ts: Vec<Gray> = LABELS
                    .iter()
                    .map(|l| render(face, l.0, px, track))
                    .collect();
                let mut sum = [0.0f32; 3];
                for s in &shots {
                    for k in 0..3 {
                        sum[k] += score(&s[k], &ts[k]);
                    }
                }
                let n = shots.len() as f32;
                let mean = sum.map(|v| v / n);
                rows.push((
                    (mean[0] + mean[1] + mean[2]) / 3.0,
                    mean,
                    name.clone(),
                    px,
                    track,
                ));
            }
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (m, per, name, px, track) in rows.iter().take(12) {
        println!(
            "{m:.3} (MASS {:.3} RESIST {:.3} INSTAB {:.3})  {name} px {px} spacing {track}",
            per[0], per[1], per[2]
        );
    }
    for want in ["Blender Pro Bold"] {
        if let Some((m, _, name, px, track)) = rows.iter().find(|r| r.2 == want) {
            println!("best {name}: {m:.3} at px {px} spacing {track}");
        }
    }
}
