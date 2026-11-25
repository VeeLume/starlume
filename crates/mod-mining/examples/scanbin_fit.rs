//! Fit a rendering of the game's HUD fonts to the learned scan.bin: for
//! every face, em size, width stretch and blur, how well the rendered
//! digits match the learned mean glyph templates (kind 2). The first step of
//! building scan.bin from the user's install instead of from labelled
//! captures.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_SCAN_BIN="$APPDATA/starlume-dev/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example scanbin_fit
//! ```

use std::path::Path;

use sc_nav_glyph::ncc_at;
use svc_capture::vision::Gray;

/// The learned records: (kind, key, feature, image 0..1).
fn records(bin: &[u8]) -> Vec<(u8, u8, u8, Gray)> {
    assert_eq!(&bin[..6], b"SLHUD1");
    let (mut i, mut out) = (6, Vec::new());
    while i < bin.len() {
        let (k, key, f) = (bin[i], bin[i + 1], bin[i + 2]);
        let w = u16::from_le_bytes([bin[i + 3], bin[i + 4]]) as usize;
        let h = u16::from_le_bytes([bin[i + 5], bin[i + 6]]) as usize;
        i += 7;
        let v = bin[i..i + w * h]
            .iter()
            .map(|&b| b as f32 / 255.0)
            .collect();
        i += w * h;
        out.push((k, key, f, Gray { w, h, v }));
    }
    out
}

/// The best NCC of `t` slid over `img` padded by `pad` on every side.
fn best(img: &Gray, t: &Gray, pad: usize) -> f32 {
    let mut p = Gray::new(img.w + 2 * pad.max(t.w), img.h + 2 * pad.max(t.h));
    let (ox, oy) = (pad.max(t.w), pad.max(t.h));
    for y in 0..img.h {
        for x in 0..img.w {
            p.v[(oy + y) * p.w + ox + x] = img.v[y * img.w + x];
        }
    }
    let mut b = f32::MIN;
    for y in 0..=(p.h - t.h) {
        for x in 0..=(p.w - t.w) {
            b = b.max(ncc_at(&p, x as i64, y as i64, t));
        }
    }
    b
}

fn main() {
    if std::env::var("FIT_PLACE").is_ok() {
        return placements();
    }
    if let Ok(which) = std::env::var("FIT_ANCHOR") {
        return anchor(which.parse().unwrap());
    }
    if std::env::var("FIT_EX").is_ok() {
        return classify();
    }
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let bin =
        std::fs::read(std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN")).unwrap();
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let fonts = svc_capture::gfxfont::parse_fonts(&movie).expect("fonts");
    let learned: Vec<(char, Gray)> = records(&bin)
        .into_iter()
        .filter(|r| r.0 == 2)
        .map(|r| (r.1 as char, r.3))
        .collect();
    let chars: Vec<char> = learned.iter().map(|l| l.0).collect();
    eprintln!("learned templates: {chars:?}");

    // Coarse: every face at a middling look.
    let mut faces: Vec<(f32, usize)> = Vec::new();
    for (i, f) in fonts.iter().enumerate() {
        let have = chars.iter().all(|c| f.glyphs.contains_key(c));
        if !have {
            continue;
        }
        let mut s = 0.0;
        for (c, t) in &learned {
            let g = f.render(&c.to_string(), 19.0, 1.0).blur(0.6);
            s += best(&g, t, 4);
        }
        let m = s / learned.len() as f32;
        println!("face {i:2} {:<28} mean {m:.3}", f.name);
        faces.push((m, i));
    }
    faces.sort_by(|a, b| b.0.total_cmp(&a.0));

    // Fine: the best three faces over em size, stretch and blur.
    for &(_, i) in faces.iter().take(3) {
        let f = &fonts[i];
        let mut top: Vec<(f32, f32, f32, f32)> = Vec::new();
        for px10 in (140..=240).step_by(5) {
            let px = px10 as f32 / 10.0;
            for st100 in (85..=135).step_by(5) {
                let st = st100 as f32 / 100.0;
                for bl10 in [0, 3, 5, 7, 9] {
                    let bl = bl10 as f32 / 10.0;
                    let mut s = 0.0;
                    for (c, t) in &learned {
                        let mut g = f.render(&c.to_string(), px, st);
                        if bl > 0.0 {
                            g = g.blur(bl);
                        }
                        s += best(&g, t, 4);
                    }
                    top.push((s / learned.len() as f32, px, st, bl));
                }
            }
        }
        top.sort_by(|a, b| b.0.total_cmp(&a.0));
        for t in top.iter().take(3) {
            println!(
                "face {i:2} {:<28} px {:4.1} stretch {:.2} blur {:.1}: mean {:.3}",
                f.name, t.1, t.2, t.3, t.0
            );
        }
        // Per char at the best look.
        let (_, px, st, bl) = top[0];
        let per: Vec<String> = learned
            .iter()
            .map(|(c, t)| {
                let mut g = f.render(&c.to_string(), px, st);
                if bl > 0.0 {
                    g = g.blur(bl);
                }
                format!("{c}:{:.2}", best(&g, t, 4))
            })
            .collect();
        println!("  {}", per.join(" "));
    }
}

/// Where `t` matches best over `img` padded by `pad`: (score, x, y) of
/// `t`'s top-left against `img`'s.
#[allow(dead_code)]
pub fn place(img: &Gray, t: &Gray, pad: usize) -> (f32, i64, i64) {
    let (ox, oy) = (pad.max(t.w), pad.max(t.h));
    let mut p = Gray::new(img.w + 2 * ox, img.h + 2 * oy);
    for y in 0..img.h {
        for x in 0..img.w {
            p.v[(oy + y) * p.w + ox + x] = img.v[y * img.w + x];
        }
    }
    let mut b = (f32::MIN, 0, 0);
    for y in 0..=(p.h - t.h) {
        for x in 0..=(p.w - t.w) {
            let s = ncc_at(&p, x as i64, y as i64, t);
            if s > b.0 {
                b = (s, x as i64 - ox as i64, y as i64 - oy as i64);
            }
        }
    }
    b
}

/// The learned cells against Blender Pro Bold at the fitted look: the
/// rendered glyph's size and where its ink sits in the 12x15 cell.
fn placements() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let bin =
        std::fs::read(std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN")).unwrap();
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let f = svc_capture::gfxfont::find_font(&movie, "Blender Pro Bold").expect("Blender Pro Bold");
    let px: f32 = std::env::var("FIT_PX").map_or(19.0, |v| v.parse().unwrap());
    let st: f32 = std::env::var("FIT_ST").map_or(1.1, |v| v.parse().unwrap());
    println!("ascent {} descent {} em-scale {}", f.ascent, f.descent, px);
    for r in records(&bin).into_iter().filter(|r| r.0 == 2) {
        let c = r.1 as char;
        let g = f.render(&c.to_string(), px, st).blur(0.7);
        let adv = f.glyphs[&c].advance;
        // the learned cell slid over the glyph: where the glyph's top-left
        // lands inside the cell is minus that offset
        let (s, x, y) = place(&g, &r.3, 6);
        println!(
            "{c}: render {}x{} advance {adv:.0} cell {}x{} ncc {s:.3} glyph at ({}, {}) in the cell",
            g.w, g.h, r.3.w, r.3.h, -x, -y
        );
    }
}

/// Name every learned digit example by the rendered examples (the reader's
/// last step), over a grid of looks: the share named right, per look.
fn classify() {
    use mod_mining::hud::{DIGIT_FONT, DigitLook};
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let bin =
        std::fs::read(std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN")).unwrap();
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let f = svc_capture::gfxfont::find_font(&movie, DIGIT_FONT).expect("font");
    let learned: Vec<(char, Gray)> = records(&bin)
        .into_iter()
        .filter(|r| r.0 == 3)
        .map(|r| (r.1 as char, r.3))
        .collect();
    let mut rows = Vec::new();
    let inks: [Option<(f32, f32)>; 6] = [
        None,
        Some((0.05, 0.3)),
        Some((0.1, 0.4)),
        Some((0.15, 0.5)),
        Some((0.2, 0.6)),
        Some((0.3, 0.8)),
    ];
    for px in [19.0f32, 19.5, 20.0] {
        for stretch in [1.1f32, 1.15, 1.2] {
            for blur in [0.7f32, 1.0, 1.3, 1.6] {
                for ink in inks {
                    let look = DigitLook {
                        px,
                        stretch,
                        blur,
                        ink,
                    };
                    let ex = mod_mining::hud::build::exemplars(&f, look);
                    let mut right = 0;
                    let mut conf = std::collections::BTreeMap::new();
                    for (c, t) in &learned {
                        let mut b = (f32::MIN, ' ');
                        for (rc, r) in &ex {
                            let s = ncc_at(t, 0, 0, r);
                            if s > b.0 {
                                b = (s, *rc);
                            }
                        }
                        if b.1 == *c {
                            right += 1;
                        } else {
                            *conf.entry(format!("{c}>{}", b.1)).or_insert(0) += 1;
                        }
                    }
                    rows.push((right, look, conf));
                }
            }
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    for (right, look, conf) in rows.iter().take(8) {
        println!("{right}/{} {look:?} {conf:?}", learned.len());
    }
}

/// Fit a label anchor (0 header, 2 COMPOSITION) under brightness ink: face,
/// em size, stretch, letter spacing.
fn anchor(which: u8) {
    use mod_mining::hud::build::tracked;
    let text = match which {
        0 => "SCAN RESULTS",
        2 => "COMPOSITION",
        _ => panic!("anchor 0 or 2"),
    };
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let bin =
        std::fs::read(std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN")).unwrap();
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let fonts = svc_capture::gfxfont::parse_fonts(&movie).expect("fonts");
    let learned = records(&bin)
        .into_iter()
        .find(|r| r.0 == 1 && r.1 == which && r.2 == 0)
        .unwrap()
        .3;
    println!("learned {}x{}", learned.w, learned.h);
    let mut rows = Vec::new();
    for (i, f) in fonts.iter().enumerate() {
        if !text.chars().all(|c| c == ' ' || f.glyphs.contains_key(&c)) {
            continue;
        }
        if !f.name.starts_with("Audimat")
            && !f.name.starts_with("Blender")
            && !f.name.starts_with("Barlow")
        {
            continue;
        }
        for px in [17.0f32, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0] {
            for stretch in [0.8f32, 0.9, 1.0, 1.1] {
                for track in [4.0f32, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0] {
                    let g = tracked(f, text, px, stretch, track).padded(2).blur(0.6);
                    if g.w > learned.w + 6 || g.h > learned.h + 6 {
                        continue;
                    }
                    let (s, x, y) = place(&learned, &g, 4);
                    rows.push((s, i, f.name.clone(), px, stretch, track, g.w, g.h, x, y));
                }
            }
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for r in rows.iter().take(10) {
        println!(
            "{:.3} face {} {} px {} stretch {} track {} -> {}x{} at ({}, {})",
            r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9
        );
    }
}
