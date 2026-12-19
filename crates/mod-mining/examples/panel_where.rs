//! Where the reader finds the SCAN RESULTS panel in each screenshot: the
//! MASS label's top-left, the fitted scale (1.0 = the 2560x1440 reference,
//! about 0.875 HUD canvas px per screen px) and the tilt.
//!
//! ```bash
//! cargo run -p mod-mining --release --example panel_where -- shot.png...
//! ```

use std::path::Path;

use mod_mining::{Search, locate_panel};
use svc_capture::Frame;

fn main() {
    mod_mining::load_scan_data(Path::new("no-own-scan.bin")).expect("scan.bin");
    for shot in std::env::args().skip(1) {
        let frame = Frame::open(Path::new(&shot)).expect("image");
        match locate_panel(&frame, Search::Full) {
            Some(p) => println!(
                "{shot}: MASS at ({:.0}, {:.0}) scale {:.3} (canvas s {:.3}) tilt {} score {:.2} parts {}",
                p.x,
                p.y,
                p.scale,
                p.scale * 0.875,
                p.angle,
                p.score,
                p.parts
            ),
            None => println!("{shot}: no panel"),
        }
    }
}
