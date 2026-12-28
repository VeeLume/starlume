//! How often recorded flights would have heard "pull up", and when.
//!
//! `STARLUME_CAPTURE`: `telemetry.jsonl.gz` files, separated by `;`.
//! `STARLUME_BRAKES`: m/s², else as for a ship nobody knows.

use std::io::{BufRead, BufReader};

use svc_nav::{Call, PullUp};

#[test]
#[ignore = "needs STARLUME_CAPTURE"]
fn recorded_flights_hear_it() {
    let files = std::env::var("STARLUME_CAPTURE").expect("set STARLUME_CAPTURE");
    let brakes = (std::env::var("STARLUME_BRAKES").ok()).and_then(|b| b.parse().ok());
    for (n, file) in files.split(';').enumerate() {
        let file = std::fs::File::open(file).expect("open the capture");
        let (mut p, mut on, mut frames) = (PullUp::default(), None, 0);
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
            let now = p.frame(ms, &frame, brakes).then(|| Call::first(&frame));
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
