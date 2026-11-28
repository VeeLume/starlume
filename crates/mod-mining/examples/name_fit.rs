//! Fit how the rock-name line is rendered: for screenshots with a known
//! rock name, score every ore candidate on the rock-name band under a grid
//! of renderings (em size, kerning, extra letter spacing) and print, per
//! rendering, how many shots the right name wins and its mean margin.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example name_fit -- truth.tsv
//! ```
//!
//! `truth.tsv`: one `<screenshot path>\t<ROCK NAME as shown>` per line.

use std::path::Path;

use mod_mining::{Catalog, NameKind, NameSet, probe_name_bands};
use svc_capture::Frame;
use svc_capture::gfxfont::Font;
use svc_capture::vision::{Gray, Scorer, Template};
use svc_data::{DataService, InstallRef};

/// A rendering to try: its label size, kerning, and the (em size, extra
/// spacing in em) pairs each ore is drawn at.
type Rendering = (f32, bool, Vec<(f32, f32)>);

/// Font units per em in the game's fonts.
const EM: f32 = 20480.0;

fn render(font: &Font, text: &str, px: f32, kern: bool, track_em: f32) -> Gray {
    let mut f = font.clone();
    if !kern {
        f.kerning.clear();
    }
    for g in f.glyphs.values_mut() {
        g.advance += track_em * EM;
    }
    f.render(text, px, 1.0).blur(0.6).padded(1)
}

fn fit(t: &Gray, w: usize, h: usize) -> Option<Template> {
    let (tw, th) = (t.w.min(w), t.h.min(h));
    let mut c = Gray::new(tw, th);
    for y in 0..th {
        c.v[y * tw..(y + 1) * tw].copy_from_slice(&t.v[y * t.w..y * t.w + tw]);
    }
    Template::new(&c)
}

fn main() {
    let truth = std::env::args().nth(1).expect("truth.tsv");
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
    let font = svc_capture::gfxfont::find_font(&movie, "Blender Pro Bold").expect("font");
    let (locale, _) = svc_data::active_locale(&p4k, None).expect("locale");
    let names = NameSet::build(&font, &catalog, &locale);
    mod_mining::load_scan_data(Path::new("no-own-scan.bin")).expect("scan.bin");
    let ores: Vec<String> = (0..names.len())
        .filter(|&i| matches!(names.get(i).kind, NameKind::Element(_)))
        .map(|i| names.get(i).text.clone())
        .collect();

    // The rock bands, read once.
    let mut shots: Vec<(Gray, String)> = Vec::new();
    for line in std::fs::read_to_string(&truth).expect("truth").lines() {
        let Some((path, want)) = line.split_once('\t') else {
            continue;
        };
        let frame = Frame::open(Path::new(path)).expect("image");
        if let Some((_, band, _)) = probe_name_bands(&frame, &names).into_iter().next() {
            shots.push((band, want.to_string()));
        }
    }
    eprintln!("{} shots with a panel, {} ores", shots.len(), ores.len());

    let mut rows = Vec::new();
    // A rendering is a set of (em size, spacing) pairs; an ore scores its
    // best over them.
    let mut grid: Vec<Rendering> = Vec::new();
    for px in [16.5f32, 17.0, 17.5] {
        for kern in [true, false] {
            for t in [0.030f32, 0.035, 0.040, 0.045, 0.050] {
                grid.push((px, kern, vec![(px, t)]));
            }
            grid.push((px, kern, [0.035, 0.040, 0.045].map(|t| (px, t)).to_vec()));
            grid.push((
                px,
                kern,
                [0.030, 0.035, 0.040, 0.045, 0.050]
                    .map(|t| (px, t))
                    .to_vec(),
            ));
        }
    }
    // The data's size instead (21 px x the panel's ~0.875), untracked.
    for px in [18.0f32, 18.2, 18.4, 18.6, 18.8] {
        grid.push((px, false, vec![(px, 0.0)]));
    }
    // ... and a few sizes around it, as the tracked set absorbs scale error.
    grid.push((18.4, false, [18.2, 18.4, 18.6].map(|p| (p, 0.0)).to_vec()));
    grid.push((
        18.4,
        false,
        [18.0, 18.2, 18.4, 18.6, 18.8].map(|p| (p, 0.0)).to_vec(),
    ));
    for (px, kern, tracks) in grid {
        {
            {
                let track = tracks.clone();
                let rendered: Vec<Vec<Gray>> = ores
                    .iter()
                    .map(|o| {
                        tracks
                            .iter()
                            .map(|&(p, t)| render(&font, o, p, kern, t))
                            .collect()
                    })
                    .collect();
                let (mut wins, mut margin, mut right) = (0, 0.0f32, 0.0f32);
                let mut misses: Vec<String> = Vec::new();
                for (band, want) in &shots {
                    let sc = Scorer::new(band);
                    let scores: Vec<f32> = rendered
                        .iter()
                        .map(|ts| {
                            ts.iter()
                                .map(|t| {
                                    fit(t, band.w, band.h)
                                        .and_then(|t| sc.best(&t, 0..i64::MAX, 0..i64::MAX, 0.0))
                                        .map_or(0.0, |b| b.0.max(0.0))
                                })
                                .fold(0.0f32, f32::max)
                        })
                        .collect();
                    let Some(wi) = ores.iter().position(|o| o == want) else {
                        continue;
                    };
                    let other = scores
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != wi)
                        .map(|(_, s)| *s)
                        .fold(0.0f32, f32::max);
                    right += scores[wi];
                    margin += scores[wi] - other;
                    if scores[wi] > other {
                        wins += 1;
                    } else {
                        misses.push(want.clone());
                    }
                }
                let n = shots.len() as f32;
                rows.push((wins, margin / n, right / n, px, kern, track, misses));
            }
        }
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
    for (wins, m, r, px, kern, track, misses) in rows.iter().take(20) {
        println!(
            "px {px:>4} kern {kern:<5} track {track:?}: {wins}/{} right, mean score {r:.3}, mean margin {m:+.3}  missed {}",
            shots.len(),
            misses.len()
        );
    }
}
