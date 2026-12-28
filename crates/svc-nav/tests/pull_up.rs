//! How often recorded flights would have heard "pull up", and when.
//!
//! `STARLUME_CAPTURE`: `telemetry.jsonl.gz` files, separated by `;`.
//! `STARLUME_SHIP`: what its engines brake and push up, m/s², its drag and
//! its combat speed, m/s, else as for a ship nobody knows.
//! `STARLUME_GROUND`: the map has flat ground so high, m.

use std::io::{BufRead, BufReader};

use svc_nav::{Call, Impact, PullUp, Ship};

#[test]
#[ignore = "needs STARLUME_CAPTURE"]
fn recorded_flights_hear_it() {
    let files = std::env::var("STARLUME_CAPTURE").expect("set STARLUME_CAPTURE");
    let mut ship = Ship::default();
    if let Ok(known) = std::env::var("STARLUME_SHIP") {
        let n: Vec<f64> = known.split(',').map(|n| n.parse().unwrap()).collect();
        [ship.engines, ship.up, ship.drag, ship.combat] =
            n.try_into().expect("engines,up,drag,combat");
    }
    let ground = std::env::var("STARLUME_GROUND").ok();
    let ground: Option<f64> = ground.map(|g| g.parse().unwrap());
    for (n, file) in files.split(';').enumerate() {
        let file = std::fs::File::open(file).expect("open the capture");
        let (mut p, mut on, mut frames) = (PullUp::default(), None, 0);
        let mut looked = i64::MIN / 2;
        let mut lines = BufReader::new(flate2::read::MultiGzDecoder::new(file)).lines();
        // Cut off where a running app still writes.
        while let Some(Ok(line)) = lines.next() {
            let Ok(mut line) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if let Some(actor) = line["frame"]["actor"].as_object_mut() {
                actor.entry("crime_stat").or_insert(0.into());
                actor.entry("player_name").or_insert("".into());
            }
            let ms = line["ms"].as_i64().unwrap();
            let Ok(frame) = serde_json::from_value::<svc_telemetry::Frame>(line["frame"].take())
            else {
                continue;
            };
            frames += 1;
            if let Some(ground) = ground
                && ms - looked >= 200
                && let Some(flight) = frame.vehicle.as_ref().and_then(|v| v.flight.as_ref())
                && let Some(altitude) = flight.instruments.altitude.map(f64::from)
            {
                looked = ms;
                let i = &flight.instruments;
                let (speed, sinks) = (f64::from(i.speed), -f64::from(i.vertical_speed));
                let way = (altitude - ground) / sinks * speed;
                let hit = (0.0..PullUp::reach(speed)).contains(&way).then(|| Impact {
                    at: [0.0; 3],
                    way,
                    speed,
                    hard: sinks,
                    down: sinks / speed,
                    altitude,
                    air: f64::from(i.atmospheric_density),
                });
                p.mapped(ms, hit.as_ref(), &ship, None);
            }
            let now = p
                .frame(ms, &frame, &ship, None)
                .then(|| Call::first(&frame, &ship));
            if now != on {
                on = now;
                let i =
                    (frame.vehicle.as_ref()).and_then(|v| Some(&v.flight.as_ref()?.instruments));
                let i = i.map(|i| (i.speed.round(), i.vertical_speed.round(), i.radar_altitude));
                println!(
                    "{n} {ms} {} {i:?}",
                    on.map_or("quiet".into(), |c| format!("{c:?}"))
                );
            }
        }
        println!("{n}: {frames} frames");
    }
}
