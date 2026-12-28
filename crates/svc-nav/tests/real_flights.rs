//! The tracker over recorded flights (Starlume's session captures): where it
//! says the ship was, against the ground the ship measured below it.
//!
//! Low over the ground the telemetry has the height of the ground itself
//! (altitude minus radar altitude). The flown path, moved over the real
//! terrain until those heights fit best, says how far off it was.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sc_nav_geo::Geo;
use svc_data::{DataService, InstallRef};
use svc_log::LogEventKind;
use svc_nav::{Ground, Spot, Tracker};

type V = [f64; 3];

/// So much of a flight is moved as one, s, and it needs so many heights.
const WINDOW: f64 = 60.0;
const HEIGHTS: usize = 25;

fn unpacked(from: &Path) -> tempfile::NamedTempFile {
    let mut text = Vec::new();
    flate2::read::MultiGzDecoder::new(std::fs::File::open(from).unwrap())
        .read_to_end(&mut text)
        .ok();
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), text).unwrap();
    file
}

/// The frames of a capture, those from before 5.0 too, which have no crime
/// stat.
fn frames_of(path: &Path) -> Vec<(i64, svc_telemetry::Frame)> {
    let text = std::fs::read_to_string(unpacked(path).path()).unwrap();
    (text.lines())
        .filter_map(|line| {
            let mut line: serde_json::Value = serde_json::from_str(line).ok()?;
            if let Some(actor) = line["frame"]["actor"].as_object_mut() {
                actor.entry("crime_stat").or_insert(0.into());
                actor.entry("player_name").or_insert("".into());
            }
            let frame = serde_json::from_value(line["frame"].take());
            let frame = frame.inspect_err(|e| eprintln!("{e}")).ok()?;
            Some((line["ms"].as_i64()?, frame))
        })
        .collect()
}

struct Low {
    t: f64,
    at: V,
    ground: f64,
    sure: f64,
}

/// The root mean square of what the heights differ by with the path moved so
/// many metres east and north.
fn misfit(low: &[Low], radius: f64, east: f64, north: f64, height: &dyn Fn(V) -> f64) -> f64 {
    let (bearing, far) = (east.atan2(north).to_degrees(), east.hypot(north));
    let off: Vec<f64> = (low.iter())
        .map(|l| height(Geo::from_fixed(l.at).step(bearing, far / radius).to_fixed()) - l.ground)
        .collect();
    (off.iter().map(|o| o * o).sum::<f64>() / off.len() as f64).sqrt()
}

#[test]
#[ignore = "needs STARLUME_REAL_P4K, STARLUME_REAL_CACHE and STARLUME_CAPTURES"]
fn recorded_flights_fit_the_ground() {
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
    let areas = cooked.star_areas(&index);
    let names = cooked.star_names(&index);
    let bodies: HashMap<&str, (&str, f64)> = (index.map.systems.iter())
        .flat_map(|s| &s.bodies)
        .map(|b| (b.id.as_str(), (b.name.as_str(), b.radius * 1000.0)))
        .collect();
    let spots: HashMap<&str, (String, Spot)> = (index.map.systems.iter())
        .flat_map(|s| &s.places)
        .filter_map(|p| {
            let (body, off) = (p.at.as_deref()?, p.offset?);
            let radius = bodies.get(body)?.1;
            let at = off.map(|x| x * 1000.0);
            let ground = Ground {
                id: body.to_owned(),
                radius,
            };
            // On the ground, not in orbit.
            let id = p.id.clone();
            ((Geo::from_fixed(at).r - radius).abs() < 8_000.0).then(|| {
                let arrival = cooked.star_arrival(&p.id);
                let spot = Spot {
                    id,
                    ground,
                    at,
                    arrival,
                };
                (p.id.as_str(), (p.name.clone(), spot))
            })
        })
        .collect();

    let only = std::env::var("CAPTURE").ok();
    let mut captures: Vec<PathBuf> = std::fs::read_dir(env("STARLUME_CAPTURES"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "capture"))
        .filter(|p| p.join("Game.log.gz").exists() && p.join("telemetry.jsonl.gz").exists())
        .filter(|p| {
            only.as_ref()
                .is_none_or(|o| p.to_string_lossy().contains(o))
        })
        .collect();
    captures.sort();
    // A position the game showed on the screen (r_DisplayInfo) while the ship
    // stood in the air: "unix ms,x,y,z" in m.
    let truth: Option<Vec<f64>> = std::env::var("STARLUME_TRUTH")
        .ok()
        .map(|t| t.split(',').map(|x| x.parse().unwrap()).collect());
    let mut grounds: HashMap<String, Option<Arc<svc_maps::Terrain>>> = HashMap::new();
    let mut fitted = Vec::new();
    // How long a look ahead takes, and where it saw the ground in the way
    // within ten seconds (the ship flew on for as long).
    let mut looks: Vec<f64> = Vec::new();
    let mut warned = 0;
    for capture in captures {
        let log = unpacked(&capture.join("Game.log.gz"));
        let mut entered: Vec<(i64, u32)> = (svc_log::read_log(log.path()).unwrap().into_iter())
            .filter_map(|e| match e.event {
                LogEventKind::AreaChanged { area, .. } => Some((
                    chrono::DateTime::parse_from_rfc3339(&e.ts)
                        .ok()?
                        .timestamp_millis(),
                    area,
                )),
                _ => None,
            })
            .collect();
        entered.sort_by_key(|e| e.0);
        if truth.is_none()
            && !(entered.iter())
                .any(|(_, a)| areas.get(a).is_some_and(|p| spots.contains_key(&**p)))
        {
            continue;
        }
        println!("{}", capture.file_name().unwrap().to_string_lossy());
        let mut entered = entered.into_iter().peekable();
        let mut tracker = Tracker::default();
        let mut low: Vec<Low> = Vec::new();
        let mut last_miss = None;
        let mut told: Option<String> = None;
        let mut bound = String::new();
        // Where the last jump ended, by the tracker, how high and facing what.
        let mut ended: Option<(Geo, f64, f64, Spot)> = None;
        let mut aim: Option<Spot> = None;
        let mut looked = f64::MIN;
        let frames = frames_of(&capture.join("telemetry.jsonl.gz"));
        println!("  {} frames", frames.len());
        for (ms, frame) in &frames {
            while let Some((at, area)) = entered.next_if(|e| told.is_none() && e.0 <= *ms) {
                let spot = areas.get(&area).and_then(|p| spots.get(&**p));
                tracker.entered(spot.map(|s| s.1.clone()));
                if spot.is_some() || tracker.state().is_some() {
                    let when = chrono::DateTime::from_timestamp_millis(at).unwrap();
                    let name = spot.map_or("somewhere else", |s| &s.0);
                    println!("  {} {name}", when.format("%H:%M:%S"));
                }
            }
            // 5.0 has it in the telemetry, before the log is written.
            let place = (frame.actor.as_ref())
                .and_then(|a| a.location.as_ref()?.hierarchy.last())
                .map(|p| p.id.to_ascii_lowercase());
            if place.is_some() && place != told {
                let spot = place.as_ref().and_then(|p| spots.get(&**names.get(p)?));
                if let Some(s) = spot {
                    let when = chrono::DateTime::from_timestamp_millis(*ms).unwrap();
                    let away = tracker.state().map(|h| gap(h.at, s.1.at));
                    println!(
                        "  {} {} by telemetry, {away:.0?} m from it",
                        when.format("%H:%M:%S"),
                        s.0
                    );
                }
                tracker.entered(spot.map(|s| s.1.clone()));
                told = place;
            }
            let to =
                (frame.vehicle.as_ref()).and_then(|v| v.quantum.as_ref()?.destination.as_ref());
            if let Some(to) = to {
                let spot = (names.get(&to.id.to_ascii_lowercase())).and_then(|p| spots.get(&**p));
                tracker.bound_for(spot.map(|s| s.1.clone()));
                aim = spot.map(|s| s.1.clone());
                if to.id != bound {
                    let arrival = spot.map(|s| s.1.arrival);
                    println!("  jump to {} ending {arrival:?} m from it", to.name);
                    bound = to.id.clone();
                }
            }
            let before = tracker.state().map(|h| h.body);
            tracker.frame(*ms, frame);
            if tracker.miss() != last_miss {
                last_miss = tracker.miss();
                println!("  known again: {last_miss:.0?}");
                low.clear();
                ended = None;
            }
            let here = tracker.state();
            if let (Some(t), Some(h)) = (&truth, &here)
                && *ms as f64 >= t[0]
                && (*ms as f64) < t[0] + 60.0
            {
                let (is, says) = (Geo::from_fixed([t[1], t[2], t[3]]), Geo::from_fixed(h.at));
                println!(
                    "  the game says {:.0} m from there, towards {:.0} (said {:.0})",
                    is.angle_to(&says) * is.r,
                    is.bearing_to(&says),
                    h.sure
                );
            }
            if let Some(h) = (here.as_ref()).filter(|h| h.speed > 60.0 && h.heading.is_some())
                && *ms as f64 / 1000.0 - looked > 2.0
            {
                looked = *ms as f64 / 1000.0;
                let terrain = (grounds.entry(h.body.clone())).or_insert_with(|| {
                    let of = cooked.star_body(&h.body).unwrap();
                    service.terrain(&install, of).unwrap()
                });
                if let Some(terrain) = terrain {
                    let start = std::time::Instant::now();
                    let ahead = tracker.ahead(&|p| terrain.height(p));
                    looks.push(start.elapsed().as_secs_f64() * 1000.0);
                    let close = (ahead.as_ref())
                        .and_then(|a| a.hits)
                        .filter(|hits| *hits < h.speed * 10.0);
                    if let (Some(hits), Some(a)) = (close, &ahead) {
                        warned += 1;
                        println!(
                            "  ground {hits:.0} m ahead at {:.0} m/s: {:.0} m up, {:.0} m below, highest {:.0}, sure {:.0}",
                            h.speed,
                            a.ship[0],
                            a.ground[0],
                            a.peaks.iter().fold(f64::MIN, |a, b| a.max(*b)),
                            h.sure
                        );
                    }
                }
            }
            if let (None, Some(here), Some(to)) = (&before, &here, aim.take_if(|_| here.is_some()))
                && let Some(i) =
                    (frame.vehicle.as_ref()).and_then(|v| Some(&v.flight.as_ref()?.instruments))
                && let (Some(altitude), Some(heading)) = (i.altitude, i.heading)
            {
                ended = Some((
                    Geo::from_fixed(here.at),
                    f64::from(altitude),
                    f64::from(heading),
                    to,
                ));
            }
            let t = *ms as f64 / 1000.0;
            let done = here.as_ref().map(|h| &h.body) != before.as_ref()
                || low.first().is_some_and(|l| t - l.t > WINDOW);
            if done && let Some(body) = before {
                let (name, radius) = bodies[body.as_str()];
                let spread = low.iter().map(|l| l.ground);
                let rough =
                    spread.clone().fold(f64::MIN, f64::max) - spread.fold(f64::MAX, f64::min);
                if low.len() >= HEIGHTS && rough > 60.0 {
                    let terrain = (grounds.entry(body.clone())).or_insert_with(|| {
                        let of = cooked.star_body(&body).unwrap();
                        service.terrain(&install, of).unwrap()
                    });
                    if let Some(terrain) = terrain {
                        let height = |p: V| terrain.height(p);
                        let still = misfit(&low, radius, 0.0, 0.0, &height);
                        let mut best = (still, 0.0, 0.0);
                        for (step, far) in [(200.0, 40), (40.0, 10), (10.0, 6)] {
                            let (_, e0, n0) = best;
                            for i in -far..=far {
                                for j in -far..=far {
                                    let (e, n) =
                                        (e0 + f64::from(i) * step, n0 + f64::from(j) * step);
                                    let m = misfit(&low, radius, e, n, &height);
                                    if m < best.0 {
                                        best = (m, e, n);
                                    }
                                }
                            }
                        }
                        let off = f64::hypot(best.1, best.2);
                        let sure = low[low.len() / 2].sure;
                        println!(
                            "  {name}: {} heights over {rough:.0} m, off by {still:.0} m of height; {:.1} m moved {off:.0} m (said {sure:.0})",
                            low.len(),
                            best.0
                        );
                        if let Some((at, high, heading, to)) = &ended {
                            let bearing = best.1.atan2(best.2).to_degrees();
                            let was = at.step(bearing, off / radius);
                            let place = Geo::from_fixed(to.at);
                            let ground = was.angle_to(&place) * radius;
                            println!(
                                "    so the jump ended {ground:.0} m over the ground from it, {:.0} m in a line, {high:.0} m up, facing {heading:.1}, the place at {:.1}",
                                ground.hypot(high + radius - place.r),
                                was.bearing_to(&place)
                            );
                        }
                        if best.0 < 8.0 {
                            fitted.push((off, sure));
                        }
                    }
                }
                low.clear();
            } else if done {
                low.clear();
            }
            let (Some(here), Some(i)) = (
                here,
                (frame.vehicle.as_ref()).and_then(|v| Some(&v.flight.as_ref()?.instruments)),
            ) else {
                continue;
            };
            let (Some(altitude), Some(radar)) = (i.altitude, i.radar_altitude) else {
                continue;
            };
            // Up to about 500 m it is the ground, higher up the altitude.
            if radar < 450.0
                && (altitude - radar).abs() > 20.0
                && low
                    .last()
                    .is_none_or(|l| t - l.t > 0.5 && gap(l.at, here.at) > 25.0)
            {
                low.push(Low {
                    t,
                    at: here.at,
                    ground: f64::from(altitude - radar),
                    sure: here.sure,
                });
            }
        }
    }
    looks.sort_by(f64::total_cmp);
    if let (Some(most), n) = (looks.last(), looks.len()) {
        println!(
            "{n} looks ahead, {warned} into the ground; {:.2} ms each, {most:.2} at most",
            looks[n / 2]
        );
    }
    let within = fitted.iter().filter(|(off, sure)| off <= sure).count();
    println!(
        "{within} of {} stretches as close as they said",
        fitted.len()
    );
}

fn gap(a: V, b: V) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
