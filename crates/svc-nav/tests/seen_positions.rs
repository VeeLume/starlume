//! The tracker against positions read off the screen (`r_DisplayInfo`)
//! during a recorded flight: how far off it was, how well the ground's
//! heights fit where the ship really was, and how far it drifts from one
//! such position to the next.
//!
//! `STARLUME_SEEN`: a line per position, `unix-ms x y z` in m, all on the
//! body `STARLUME_BODY`; `STARLUME_CAPTURE`: the flight's `telemetry.jsonl.gz`.

use std::io::Read;

use sc_nav_geo::Geo;
use svc_data::{DataService, InstallRef};
use svc_nav::{ByHeight, Call, Ground, PullUp, Ship, Tracker};

#[test]
#[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE, STARLUME_CAPTURE, STARLUME_SEEN and STARLUME_BODY"]
fn against_positions_seen() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let install = InstallRef {
        channel_key: "live".into(),
        p4k_path: env("STARLUME_REAL_P4K").into(),
        build_id: "None".into(),
        version: std::env::var("STARLUME_REAL_VERSION").unwrap_or_else(|_| "real.1".into()),
    };
    let service = DataService::new(env("STARLUME_REAL_CACHE").into());
    let cooked = service.load(&install, |_| {}).expect("read the game data");
    let index = cooked.star_map();
    let id = env("STARLUME_BODY");
    let radius = (index.map.systems.iter().flat_map(|s| &s.bodies))
        .find(|b| b.id == id)
        .map(|b| b.radius * 1000.0)
        .expect("a body of that id");
    let terrain = (service
        .terrain(&install, cooked.star_body(&id).unwrap())
        .unwrap())
    .unwrap();
    let known = cooked.star_air(&id).expect("a body with air");
    let ground = Ground { id, radius };
    let mut seen = std::fs::read_to_string(env("STARLUME_SEEN"))
        .unwrap()
        .lines()
        .map(|l| {
            let n: Vec<f64> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
            (n[0] as i64, [n[1], n[2], n[3]])
        })
        .collect::<Vec<_>>()
        .into_iter()
        .peekable();
    let mut text = Vec::new();
    // Cut off where the running app still writes.
    flate2::read::MultiGzDecoder::new(std::fs::File::open(env("STARLUME_CAPTURE")).unwrap())
        .read_to_end(&mut text)
        .ok();
    let known = |high: f64| known.at(high);
    let air: ByHeight = Some(&known);
    let ship = Ship::default();
    let mut set = Tracker::default();
    let (mut warning, mut said) = (PullUp::default(), false);
    let (mut last_look, mut looks, mut took) = (0, 0, 0.0);
    let (mut last_seen, mut last_warn) = (0, 0);
    for line in String::from_utf8_lossy(&text).lines() {
        let Ok(mut line) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let ms = line["ms"].as_i64().unwrap();
        if seen.peek().is_none() && ms > last_seen + 20_000 {
            break;
        }
        let Ok(frame) = serde_json::from_value::<svc_telemetry::Frame>(line["frame"].take()) else {
            continue;
        };
        set.frame(ms, &frame);
        let flight = frame.vehicle.as_ref().and_then(|v| v.flight.as_ref());
        let Some(i) = flight.map(|f| &f.instruments) else {
            continue;
        };
        if let Some((_, at)) = seen.next_if(|s| s.0 <= ms) {
            let is = Geo::from_fixed(at);
            let (alt, radar) = (i.altitude.unwrap_or(0.0), i.radar_altitude.unwrap_or(0.0));
            let drift = (set.state()).map(|h| Geo::from_fixed(h.at).angle_to(&is) * radius);
            println!(
                "{ms} after {:.0} s and at most {:.0} m said: {:.0?} m off | alt {alt:.0} (seen {:.0}) radar {radar:.0} | ground measured {:.0}, map {:.0}",
                (ms - last_seen) as f64 / 1000.0,
                set.state().map_or(0.0, |h| h.sure),
                drift,
                is.r - radius,
                alt - radar,
                terrain.height(at),
            );
            println!("    taken: {}", set.seen(&ground, at));
            last_seen = ms;
        }
        if ms >= last_look + 200 {
            last_look = ms;
            let start = std::time::Instant::now();
            let impact = set.impact(PullUp::reach(f64::from(i.speed)), &|p| terrain.height(p));
            if let Some(impact) = impact {
                took += start.elapsed().as_secs_f64();
                looks += 1;
                if let Some(i) = impact.filter(|i| i.hard > 15.0) {
                    println!(
                        "    {ms} hits the ground in {:.0} m at {:.0} m/s, {:.0} into it",
                        i.way, i.speed, i.hard
                    );
                }
                warning.mapped(ms, impact.as_ref(), &ship, air);
            }
        }
        let now = warning.frame(ms, &frame, &ship, air);
        if now != said {
            said = now;
            println!(
                "{ms} {:?} at {:.0} m/s, {:.0} up, {:.0} over the ground, position off by {:.0} at most",
                now.then(|| Call::first(&frame, &ship)),
                i.speed,
                i.vertical_speed,
                i.radar_altitude.unwrap_or(0.0),
                set.state().map_or(0.0, |h| h.sure),
            );
        }
        if ms > last_warn + 1000
            && let Some(a) = set.ahead(&|p| terrain.height(p))
        {
            last_warn = ms;
            let gap = (a.ship.iter().zip(&a.ground)).map(|(s, g)| s - g);
            println!(
                "    {ms} {:.0} m/s, over the ground {:.0} by the map, {:.0} measured; least ahead {:.0}; into it in {:.0?}",
                set.state().map_or(0.0, |h| h.speed),
                a.ship[0] - a.ground[0],
                i.radar_altitude.unwrap_or(0.0),
                gap.fold(f64::MAX, f64::min),
                a.hits
            );
        }
    }
    println!(
        "{looks} looks ahead, {:.2} ms each",
        took * 1000.0 / f64::from(looks)
    );
}
