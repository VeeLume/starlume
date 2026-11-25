//! Write a scan.bin built from the install's HUD font, to measure it
//! against the learned one with `scan_read` and `fieldacc.py`. The anchors
//! are taken from `STARLUME_SCAN_BIN` until they are rendered too.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//! STARLUME_SCAN_BIN="$APPDATA/starlume-dev/mining/scan.bin" \
//!   cargo run -p mod-mining --release --example scanbin_build -- out/scan.bin
//! ```

use std::path::Path;

fn main() {
    let out = std::env::args().nth(1).expect("output path");
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("STARLUME_REAL_P4K");
    let learned =
        std::fs::read(std::env::var("STARLUME_SCAN_BIN").expect("STARLUME_SCAN_BIN")).unwrap();
    let movie = svc_data::read_p4k_file(Path::new(&p4k), None, svc_data::HUD_FONTS).expect("fonts");
    let font =
        svc_capture::gfxfont::find_font(&movie, mod_mining::hud::DIGIT_FONT).expect("digit font");
    // The learned anchors (kind 1), as they are.
    let mut anchors = Vec::new();
    let mut i = 6;
    while i < learned.len() {
        let w = u16::from_le_bytes([learned[i + 3], learned[i + 4]]) as usize;
        let h = u16::from_le_bytes([learned[i + 5], learned[i + 6]]) as usize;
        let end = i + 7 + w * h;
        // KEEP_KINDS=2,3 keeps the learned records of those kinds too.
        let keep = std::env::var("KEEP_KINDS").unwrap_or_default();
        if learned[i] == 1 || keep.split(',').any(|k| k == learned[i].to_string()) {
            anchors.extend_from_slice(&learned[i..end]);
        }
        i = end;
    }
    let mut bin = mod_mining::hud::scan_bin(&font, look(), &anchors);
    // DROP_KINDS=2 drops the rendered records of those kinds.
    if let Ok(drop) = std::env::var("DROP_KINDS") {
        let (mut out, mut i) = (bin[..6].to_vec(), 6);
        let n_kept = anchors.len() + 6;
        while i < bin.len() {
            let w = u16::from_le_bytes([bin[i + 3], bin[i + 4]]) as usize;
            let h = u16::from_le_bytes([bin[i + 5], bin[i + 6]]) as usize;
            let end = i + 7 + w * h;
            if i < n_kept || !drop.split(',').any(|k| k == bin[i].to_string()) {
                out.extend_from_slice(&bin[i..end]);
            }
            i = end;
        }
        bin = out;
    }
    std::fs::write(&out, &bin).unwrap();
    println!("wrote {out}: {} bytes", bin.len());
}

/// The look, from FIT_* overrides (the fitted one otherwise).
fn look() -> mod_mining::hud::DigitLook {
    let mut l = mod_mining::hud::DIGIT_LOOK;
    let f = |k: &str| std::env::var(k).ok().map(|v| v.parse::<f32>().unwrap());
    if let Some(v) = f("FIT_PX") {
        l.px = v;
    }
    if let Some(v) = f("FIT_ST") {
        l.stretch = v;
    }
    if let Some(v) = f("FIT_BLUR") {
        l.blur = v;
    }
    if let (Some(lo), Some(hi)) = (f("FIT_LO"), f("FIT_HI")) {
        l.ink = Some((lo, hi));
    }
    eprintln!("look {l:?}");
    l
}
