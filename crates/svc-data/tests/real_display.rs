//! The position read off real screenshots of the game's `r_DisplayInfo`, with
//! the bodies of the real game data.
//!
//! `STARLUME_SHOTS`: a folder of the game's screenshots, the newest
//! `STARLUME_NEWEST` of them with the display on.

use std::path::PathBuf;
use std::time::Instant;

use svc_capture::{Frame, Rect};
use svc_data::display::{CORNER, Display};
use svc_data::{DataService, InstallRef};

#[test]
#[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE, STARLUME_REAL_VERSION, STARLUME_SHOTS and STARLUME_NEWEST"]
fn screenshots_say_where_they_are() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let install = InstallRef {
        channel_key: "live".into(),
        p4k_path: env("STARLUME_REAL_P4K").into(),
        build_id: "None".into(),
        version: env("STARLUME_REAL_VERSION"),
    };
    let service = DataService::new(env("STARLUME_REAL_CACHE").into());
    let cooked = service.load(&install, |_| {}).expect("read the game data");
    let start = Instant::now();
    let display = Display::open(&install, &cooked).unwrap();
    println!("opened in {:?}", start.elapsed());
    let mut files: Vec<PathBuf> = std::fs::read_dir(env("STARLUME_SHOTS"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort_by_key(|f| f.metadata().unwrap().modified().unwrap());
    files.drain(..files.len() - env("STARLUME_NEWEST").parse::<usize>().unwrap());
    let (mut read, mut on_body) = (0, 0);
    for file in &files {
        let shot = Frame::open(file).unwrap();
        let (w, h) = CORNER;
        let x = shot.width() - w;
        let corner = shot.crop(Rect { x, y: 0, w, h });
        let start = Instant::now();
        let seen = display.read(corner.as_raw(), w, h);
        let took = start.elapsed();
        read += usize::from(seen.is_ok());
        if let Ok(Some(seen)) = &seen {
            on_body += 1;
            assert!(cooked.star_body(&seen.body).is_some(), "{seen:?}");
        }
        println!("{took:?} {:?} {seen:?}", file.file_name().unwrap());
    }
    println!("{read} of {} read, {on_body} on a body", files.len());
    assert!(!files.is_empty() && read * 10 >= files.len() * 8);
}
