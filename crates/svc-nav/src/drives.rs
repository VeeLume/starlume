//! Which quantum drive a ship has fitted, and so how long a way takes.
//!
//! The telemetry does not name the drive, but it shows what it does:
//!
//! - as a jump begins, the game says how long it takes, by a formula the
//!   drives' data gives too: 22 straight jumps (5.0) were 0.05 s off at most,
//!   and mostly one drive of a size is that near;
//! - how long it spools is seen before the first jump;
//! - what it burns per Gm shows on a course to a known place
//!   ([`crate::Routes`]).
//!
//! What was seen of a ship is kept, not the drive: when something new does not
//! fit it any more, another drive was fitted, and only the new counts. A
//! crafted drive has other values than the game data and fits none.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use svc_telemetry::{Frame, QuantumState};

/// Shorter jumps are not straight ones: they go around a planet, m.
const STRAIGHT: f64 = 1e8;
/// The game's time and the formula's are the same but for this, s, and what
/// passed until the first frame of the jump.
const SAME: f64 = 0.02;
/// Frames further apart than this are no run, s.
const PAUSE: f64 = 0.4;
/// So many jumps are kept.
const JUMPS: usize = 4;
/// Spooling takes this much longer than the data says, s: the same for the
/// four drives seen (5.0).
const LATER: f64 = 0.98;
/// How near a spool time is to its drive's, s,
const SPOOL: f64 = 0.12;
/// and two of them to one another. One in ten was off by up to 3 s.
const ALIKE: f64 = 0.08;
/// Drives burn what the data says to this share.
const BURNS: f64 = 0.001;
/// Times further apart than this are no answer.
const SPREAD: f64 = 1.5;

/// A drive that fits a ship.
#[derive(Clone)]
pub struct Drive {
    /// `None`: the game names it nowhere.
    pub name: Option<String>,
    /// What it burns per Gm, in millionths of an SCU.
    pub burns: f64,
    /// By the game data, s.
    pub spool: f64,
    /// How long a jump of so many m takes, s.
    pub time: Arc<dyn Fn(f64) -> f64 + Send + Sync>,
}

/// What was seen of a ship's drive.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// The last jumps: how far, m, and between which times the formula's has
    /// to be, s.
    jumps: Vec<[f64; 3]>,
    /// How long it spools, s.
    spool: Option<f64>,
    burns: Option<f64>,
}

impl Seen {
    fn fits(&self, drive: &Drive) -> bool {
        let jump = |[far, from, to]: &[f64; 3]| (*from..=*to).contains(&(drive.time)(*far));
        self.jumps.iter().all(jump)
            && (self.spool).is_none_or(|s| (s - LATER - drive.spool).abs() < SPOOL)
            && (self.burns).is_none_or(|b| (b / drive.burns - 1.0).abs() < BURNS)
    }
}

/// How long the way of a course takes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CourseTrip {
    /// Gm; `None` while the drives it can be burn differently.
    pub far: Option<f64>,
    /// s, with the quickest and the slowest drive it can be. The same when it
    /// is known.
    pub quickest: f64,
    pub slowest: f64,
}

#[derive(Default)]
pub struct Drives {
    /// The drives that fit a ship, by its class name.
    fitting: HashMap<String, Vec<Drive>>,
    seen: HashMap<String, Seen>,
    /// The ship of the last frame, when, and whether it was travelling.
    last: Option<(String, i64, bool)>,
    /// The spooling that is on: since when, from what, to when, to what.
    spooling: Option<[f64; 4]>,
    /// The last spool times of the ship, s.
    spools: Vec<f64>,
    changed: bool,
}

impl Drives {
    pub fn fit(&mut self, ship: String, drives: Vec<Drive>) {
        self.fitting.insert(ship, drives);
    }

    /// As earlier runs of the app saw it.
    pub fn remember(&mut self, seen: HashMap<String, Seen>) {
        for (ship, seen) in seen {
            self.seen.entry(ship).or_insert(seen);
        }
    }

    /// All of it, once there is something new.
    pub fn take_changed(&mut self) -> Option<HashMap<String, Seen>> {
        std::mem::take(&mut self.changed).then(|| self.seen.clone())
    }

    /// There is something new.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// The ones it can be; none of them while nothing was seen.
    fn left(&self, ship: &str) -> Vec<&Drive> {
        let seen = self.seen.get(ship);
        let Some((seen, all)) = seen.zip(self.fitting.get(ship)) else {
            return Vec::new();
        };
        all.iter().filter(|d| seen.fits(d)).collect()
    }

    /// The drive a ship has, once there is one it can be.
    pub fn drive(&self, ship: &str) -> Option<&Drive> {
        match self.left(ship)[..] {
            [one] => Some(one),
            _ => None,
        }
    }

    /// The way that costs a `ship` so much `fuel`. `legs`: the jumps of one so
    /// long, both Gm. What one waits between them is not in the time.
    pub fn trip(
        &self,
        ship: &str,
        fuel: f64,
        legs: impl Fn(f64) -> Vec<f64>,
    ) -> Option<CourseTrip> {
        let ways: Vec<(f64, f64)> = (self.left(ship).iter())
            .map(|d| fuel / d.burns)
            .zip(self.left(ship))
            .map(|(far, d)| (far, legs(far).iter().map(|leg| (d.time)(leg * 1e9)).sum()))
            .collect();
        let far = ways.first()?.0;
        let one = ways.iter().all(|w| (w.0 / far - 1.0).abs() < BURNS);
        let quickest = ways.iter().map(|w| w.1).fold(f64::INFINITY, f64::min);
        let slowest = ways.iter().map(|w| w.1).fold(0.0, f64::max);
        let straight = ways.iter().all(|w| w.0 * 1e9 >= STRAIGHT);
        (straight && slowest <= quickest * SPREAD).then_some(CourseTrip {
            far: one.then_some(far),
            quickest,
            slowest,
        })
    }

    /// Something new about a ship's drive. What does not go together with it
    /// was another drive.
    fn note(&mut self, ship: &str, new: Seen) {
        let was = self.seen.get(ship).cloned().unwrap_or_default();
        let mut jumps = was.jumps.clone();
        jumps.extend(&new.jumps);
        let over = jumps.len().saturating_sub(JUMPS);
        jumps.drain(..over);
        let both = Seen {
            jumps,
            spool: new.spool.or(was.spool),
            burns: new.burns.or(was.burns),
        };
        let Some(all) = self.fitting.get(ship) else {
            return;
        };
        // What no drive does was measured wrong. A jump is not: that is a
        // crafted one.
        if new.jumps.is_empty() && !all.iter().any(|d| new.fits(d)) {
            return;
        }
        let now = if all.iter().any(|d| both.fits(d)) {
            both
        } else {
            new
        };
        if now != was {
            self.seen.insert(ship.to_owned(), now);
            self.changed = true;
        }
    }

    /// What it burns per Gm, as a course to a known place had it.
    pub fn burns(&mut self, ship: &str, burns: f64) {
        let burns = Some(burns);
        if self.seen.get(ship).is_none_or(|s| s.burns != burns) {
            self.note(
                ship,
                Seen {
                    burns,
                    ..Seen::default()
                },
            );
        }
    }

    /// A frame of the telemetry, received at `ms`.
    pub fn frame(&mut self, ms: i64, frame: &Frame) {
        let vehicle = frame.vehicle.as_ref();
        let Some((vehicle, drive)) = vehicle.and_then(|v| Some((v, v.quantum.as_ref()?))) else {
            (self.last, self.spooling) = (None, None);
            return;
        };
        let ship = vehicle.class_name.as_str();
        let travels = drive.state == QuantumState::Traveling;
        let last = self.last.take();
        let same = last.as_ref().is_some_and(|(was, ..)| was == ship);
        if !same {
            self.spooling = None;
            self.spools.clear();
        }
        let since = (last.filter(|_| same))
            .map(|(_, at, travelled)| ((ms - at) as f64 / 1000.0, travelled))
            .filter(|(s, _)| (0.0..PAUSE).contains(s));

        // The first frame of a jump: all of it is still ahead. One come into
        // on the way says nothing.
        if let (true, Some((passed, false))) = (travels, since)
            && let Some((far, eta)) = drive.remaining_m.zip(drive.eta_s.map(f64::from))
            && far >= STRAIGHT
        {
            let jumps = vec![[far, eta - SAME, eta + passed + SAME]];
            self.note(
                ship,
                Seen {
                    jumps,
                    ..Seen::default()
                },
            );
        }
        // The jump has begun, but says nothing yet: the next one is the first.
        let begun = travels && (drive.eta_s.is_some() || since.is_some_and(|(_, t)| t));
        self.spool(
            ship,
            ms as f64 / 1000.0,
            f64::from(drive.spool),
            since.is_some(),
        );
        self.last = Some((ship.to_owned(), ms, begun));
    }

    fn spool(&mut self, ship: &str, now: f64, spool: f64, runs: bool) {
        let on = self.spooling.filter(|_| runs);
        self.spooling = match on {
            _ if spool <= 0.0 => None,
            Some([since, from, _, to]) if spool < 1.0 && spool > to => {
                Some([since, from, now, spool])
            }
            // Between two steps of the game it stands still.
            Some(on) if spool == on[3] => Some(on),
            Some([since, from, until, to]) if spool >= 1.0 && to < 1.0 => {
                if to - from > 0.9 {
                    self.spooled(ship, (until - since) / (to - from));
                }
                None
            }
            _ if spool < 0.1 => Some([now, spool, now, spool]),
            _ => None,
        };
    }

    /// It takes two alike to believe one, and three against a jump.
    fn spooled(&mut self, ship: &str, took: f64) {
        self.spools.push(took);
        let sure = (self.seen.get(ship)).is_some_and(|s| !s.jumps.is_empty());
        let over = self.spools.len().saturating_sub(if sure { 3 } else { 2 });
        self.spools.drain(..over);
        let most = self.spools.iter().copied().fold(0.0, f64::max);
        let least = self.spools.iter().copied().fold(f64::INFINITY, f64::min);
        if self.spools.len() < (if sure { 3 } else { 2 }) || most - least > ALIKE {
            return;
        }
        let known = |seen: &Seen| {
            seen.spool.is_some_and(|s| (s - took).abs() < ALIKE)
                || !seen.jumps.is_empty()
                    && self
                        .left(ship)
                        .iter()
                        .any(|d| (took - LATER - d.spool).abs() < SPOOL)
        };
        if !self.seen.get(ship).is_some_and(known) {
            let spool = Some(self.spools.iter().sum::<f64>() / self.spools.len() as f64);
            self.note(
                ship,
                Seen {
                    spool,
                    ..Seen::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gone after 10 s, then at `speed` Gm/s.
    fn drive(name: &str, burns: f64, spool: f64, speed: f64) -> Drive {
        Drive {
            name: Some(name.into()),
            burns,
            spool,
            time: Arc::new(move |m| 10.0 + m / 1e9 / speed),
        }
    }

    fn drives() -> Drives {
        let mut drives = Drives::default();
        let all = vec![
            drive("Slow", 5000.0, 4.0, 0.1),
            drive("Quick", 5000.0, 5.0, 0.125),
            drive("Thrifty", 4000.0, 5.0, 0.11),
        ];
        drives.fit("Ship".into(), all);
        drives
    }

    fn straight(far: f64) -> Vec<f64> {
        vec![far]
    }

    struct Flight {
        drives: Drives,
        ms: i64,
    }

    impl Flight {
        fn new() -> Self {
            Self {
                drives: drives(),
                ms: 0,
            }
        }

        fn frame(&mut self, state: &str, spool: f64, left: Option<(f64, f64)>) {
            let mut frame: serde_json::Value =
                serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
            frame["vehicle"]["class_name"] = "Ship".into();
            frame["vehicle"]["quantum"] = serde_json::json!({
                "state": state, "spool": spool, "calibration": 0.0, "destination": null,
                "eta_s": left.map(|l| l.1), "remaining_m": left.map(|l| l.0 * 1e9),
            });
            self.ms += 50;
            let frame = serde_json::from_value(frame).unwrap();
            self.drives.frame(self.ms, &frame);
        }

        /// Spool up in `s`.
        fn spool(&mut self, s: f64) {
            let steps = (s / 0.05).round() as i32;
            for n in 0..=steps {
                self.frame("Idle", f64::from(n) / f64::from(steps), None);
            }
        }

        fn jump(&mut self, gm: f64, s: f64) {
            self.frame("Aligning", 1.0, None);
            self.frame("Traveling", 1.0, None);
            self.frame("Traveling", 1.0, Some((gm, s)));
            self.frame("Traveling", 1.0, Some((gm - 0.1, s - 1.0)));
            self.frame("Cooldown", 0.0, None);
        }

        fn is(&self) -> Option<&str> {
            self.drives.drive("Ship")?.name.as_deref()
        }
    }

    #[test]
    fn one_jump_tells_the_drive() {
        let mut flight = Flight::new();
        flight.jump(20.0, 170.0);
        assert_eq!(flight.is(), Some("Quick"));
        assert!(flight.drives.take_changed().is_some());
        let trip = flight.drives.trip("Ship", 50_000.0, straight).unwrap();
        assert_eq!(
            (trip.far, trip.quickest, trip.slowest),
            (Some(10.0), 90.0, 90.0)
        );
        // With a stop it takes longer.
        let stop = |far: f64| vec![far - 4.0, 4.0];
        let trip = flight.drives.trip("Ship", 50_000.0, stop).unwrap();
        assert_eq!((trip.far, trip.quickest), (Some(10.0), 100.0));
        // Around a planet it says nothing, and no other drive.
        flight.jump(0.001, 28.0);
        assert_eq!(flight.is(), Some("Quick"));
    }

    #[test]
    fn a_jump_come_into_on_the_way_tells_nothing() {
        let mut flight = Flight::new();
        flight.frame("Traveling", 1.0, Some((20.0, 170.0)));
        flight.frame("Traveling", 1.0, Some((19.0, 162.0)));
        assert_eq!(flight.is(), None);
        assert_eq!(flight.drives.take_changed(), None);
        assert_eq!(flight.drives.trip("Ship", 50_000.0, straight), None);
    }

    #[test]
    fn spooling_and_fuel_tell_it_before_the_first_jump() {
        let mut flight = Flight::new();
        // One of them was off.
        flight.spool(9.0);
        flight.spool(6.0);
        assert_eq!(flight.drives.take_changed(), None);
        flight.spool(6.0);
        assert_eq!(flight.is(), None, "two spool as long");
        let trip = flight.drives.trip("Ship", 20_000.0, straight).unwrap();
        assert_eq!(trip.far, None);
        assert!((trip.quickest - 42.0).abs() < 0.01 && (trip.slowest - 55.45).abs() < 0.01);
        flight.drives.burns("Ship", 4000.0);
        assert_eq!(flight.is(), Some("Thrifty"));
    }

    #[test]
    fn another_drive_is_noticed() {
        let mut flight = Flight::new();
        flight.jump(20.0, 170.0);
        flight.jump(20.0, 210.0);
        assert_eq!(flight.is(), Some("Slow"));
        // By spooling alone too, but not by one or two that were off.
        flight.spool(6.0);
        flight.spool(6.0);
        assert_eq!(flight.is(), Some("Slow"));
        flight.spool(6.0);
        assert_eq!(flight.is(), None);
        flight.jump(30.0, 250.0);
        assert_eq!(flight.is(), Some("Quick"));
    }

    #[test]
    fn a_crafted_drive_is_none_of_them() {
        let mut flight = Flight::new();
        flight.jump(20.0, 150.0);
        assert_eq!(flight.is(), None);
        assert_eq!(flight.drives.trip("Ship", 50_000.0, straight), None);
    }

    #[test]
    fn what_no_drive_does_changes_nothing() {
        let mut flight = Flight::new();
        flight.jump(20.0, 170.0);
        for _ in 0..3 {
            flight.spool(8.0);
        }
        flight.drives.burns("Ship", 9000.0);
        assert_eq!(flight.is(), Some("Quick"));
    }

    #[test]
    fn it_is_known_the_next_time() {
        let mut flight = Flight::new();
        flight.jump(20.0, 170.0);
        let seen = serde_json::to_string(&flight.drives.take_changed().unwrap()).unwrap();
        let mut next = drives();
        next.remember(serde_json::from_str(&seen).unwrap());
        assert_eq!(
            next.drive("Ship").and_then(|d| d.name.as_deref()),
            Some("Quick")
        );
    }
}
