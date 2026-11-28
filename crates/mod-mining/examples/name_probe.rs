//! Why a name reads wrong: for each screenshot, the rock-name band and the
//! first composition row's name band as the reader samples them, with the
//! top ore candidates' scores. Writes each band as `<shot>.<band>.pgm`
//! beside `out_dir`.
//!
//! ```bash
//! STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
//!   cargo run -p mod-mining --release --example name_probe -- out_dir shot.png...
//! ```

use std::path::Path;

use mod_mining::{Catalog, NameSet, probe_name_bands};
use svc_capture::Frame;
use svc_data::{DataService, InstallRef};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("out dir");
    std::fs::create_dir_all(&out).expect("out dir");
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
    for shot in args {
        let frame = Frame::open(Path::new(&shot)).expect("image");
        let stem = Path::new(&shot)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let bands = probe_name_bands(&frame, &names);
        if bands.is_empty() {
            println!("{stem}: no panel");
            continue;
        }
        for (label, g, scores) in bands {
            let top: Vec<String> = scores
                .iter()
                .take(5)
                .map(|(t, s)| format!("{t} {s:.3}"))
                .collect();
            println!("{stem} {label} {}x{}: {}", g.w, g.h, top.join(" | "));
            let px: Vec<u8> =
                g.v.iter()
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
                    .collect();
            let mut pgm = format!("P5 {} {} 255\n", g.w, g.h).into_bytes();
            pgm.extend(px);
            std::fs::write(Path::new(&out).join(format!("{stem}.{label}.pgm")), pgm).unwrap();
        }
    }
}
