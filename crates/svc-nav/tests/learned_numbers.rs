//! What the numbers of a game server stand for, over real sessions: their
//! logs and Starlume's captures of the same evenings, in the order it all
//! came in. Says for every course whether its number was known by then.
//!
//! `STARLUME_LOGS="a.log;b.log" STARLUME_CAPTURES="a.gz;b.gz" cargo test
//! --workspace --test learned_numbers -- --ignored --nocapture`

use std::path::Path;

use svc_log::LogEventKind as E;
use svc_nav::Numbers;

enum Came {
    Log(E),
    Frame(Box<svc_telemetry::Frame>),
}

#[test]
#[ignore = "needs real logs and captures"]
fn courses_are_known_from_the_second_time_on() {
    let files = |name: &str| std::env::var(name).unwrap_or_default();
    let mut all: Vec<(i64, Came)> = Vec::new();
    for log in files("STARLUME_LOGS").split(';') {
        for event in svc_log::read_log(Path::new(log)).unwrap() {
            let at = chrono::DateTime::parse_from_rfc3339(&event.ts).unwrap();
            all.push((at.timestamp_millis(), Came::Log(event.event)));
        }
    }
    for capture in files("STARLUME_CAPTURES")
        .split(';')
        .filter(|c| !c.is_empty())
    {
        let frames = svc_telemetry::capture::read(Path::new(capture)).unwrap();
        all.extend(
            frames
                .into_iter()
                .map(|(ms, f)| (ms, Came::Frame(Box::new(f)))),
        );
    }
    all.sort_by_key(|(at, _)| *at);

    let mut numbers = Numbers::default();
    let (mut courses, mut known) = (0, 0);
    let mut set: Option<String> = None;
    for (at, came) in all {
        match came {
            Came::Frame(frame) => numbers.frame(at, &frame),
            Came::Log(E::ShardJoined { shard }) => {
                println!("on {shard}");
                numbers.joined(at, &shard);
            }
            Came::Log(E::BodyLoaded { entity, body }) => numbers.body(&entity, &body),
            Came::Log(E::QuantumTargetSelected {
                vehicle_class,
                destination,
            }) => {
                numbers.course(at, &destination, vehicle_class.as_deref());
                if svc_nav::is_number(&destination) {
                    let is = numbers.bound(vehicle_class.as_deref().unwrap_or_default());
                    println!("  course to {destination}: {is:?}");
                    courses += 1;
                    known += usize::from(is.is_some());
                }
                set = Some(destination);
            }
            Came::Log(E::QuantumArrived { vehicle_class }) => {
                numbers.arrived(at, vehicle_class.as_deref());
                let is = set.as_deref().and_then(|to| numbers.get(to));
                println!("  arrived: {is:?}");
            }
            Came::Log(E::AreaChanged { area, .. }) => numbers.area(at, area),
            Came::Log(_) => {}
        }
    }
    println!("{known} of {courses} courses known as they were set");
}
