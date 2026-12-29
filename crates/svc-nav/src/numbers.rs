//! Which place each of a game server's numbers is.
//!
//! Since 5.0 the log mostly gives a quantum destination as its entity id on
//! that shard. The id says nothing by itself and is another one on every
//! shard, but a shard keeps it, for days and through many sessions. So each
//! one is learned once: the planets and moons as the log loads them, a
//! station or outpost by the first jump there, or before that by how far it
//! is ([`crate::Routes`]). From then on it is known as soon as the course is
//! set.
//!
//! Fed with the log's events and the telemetry's drive, times in Unix ms.
//! What a [`Known`] means as a place, the game data says, not this.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use svc_telemetry::{Frame, QuantumState};

/// So many shards are kept, those joined last.
const KEEP: usize = 60;
/// The log has the arrival this soon before or after the drive stops, ms.
const TOGETHER: i64 = 20_000;
/// An area come into within this long after an arrival is where the jump
/// went, ms: the last stretch is flown by hand (24 to 66 s in the logs seen).
const FOLLOWS: i64 = 90_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Known {
    /// By the game's name: a record's (`RR_P3_L3`), or a body's entity
    /// (`OOC_Stanton_3b_Wala`).
    Named(String),
    /// The areas come into right after arriving there, in order
    /// (`svc_data::area_id`). The body around a place can come before it.
    Near(Vec<u32>),
    /// The star map entry that is as far away as the fuel for it says.
    Far(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shard {
    pub name: String,
    /// When it was joined last.
    pub joined: i64,
    pub known: BTreeMap<String, Known>,
}

/// A course that was set.
#[derive(Debug)]
struct Course {
    number: String,
    at: i64,
    /// The class of the ship it was set in.
    ship: Option<String>,
}

impl Course {
    fn is_of(&self, ship: Option<&str>) -> bool {
        let one = self.ship.as_deref().zip(ship);
        one.is_none_or(|(set_in, ship)| set_in == ship)
    }
}

/// One run of the drive: a way can have several.
#[derive(Debug)]
struct Run {
    began: i64,
    seen: i64,
    /// It still runs.
    on: bool,
    to: Option<String>,
}

#[derive(Debug, Default)]
pub struct Numbers {
    /// The one joined last at the end.
    shards: Vec<Shard>,
    /// The player is on the last of them.
    on: bool,
    /// The one set last in each ship: a crew has several.
    courses: Vec<Course>,
    run: Option<Run>,
    /// The number arrived at, when, and the areas since.
    reached: Option<(String, i64, Vec<u32>)>,
    changed: bool,
}

impl Numbers {
    /// As earlier runs of the app learned it.
    pub fn remember(&mut self, shards: Vec<Shard>) {
        let newer = std::mem::replace(&mut self.shards, shards);
        for shard in newer {
            let mut known = self
                .take(&shard.name)
                .map_or_else(Default::default, |s| s.known);
            known.extend(shard.known);
            self.shards.push(Shard { known, ..shard });
        }
    }

    fn take(&mut self, name: &str) -> Option<Shard> {
        let n = self.shards.iter().position(|s| s.name == name)?;
        Some(self.shards.remove(n))
    }

    fn shard(&mut self) -> Option<&mut Shard> {
        self.shards.last_mut().filter(|_| self.on)
    }

    pub fn joined(&mut self, at: i64, name: &str) {
        self.left();
        let known = self.take(name).map_or_else(Default::default, |s| s.known);
        self.shards.push(Shard {
            name: name.to_owned(),
            joined: at,
            known,
        });
        let over = self.shards.len().saturating_sub(KEEP);
        self.shards.drain(..over);
        self.on = true;
        self.changed = true;
    }

    /// No shard any more.
    pub fn left(&mut self) {
        self.courses.clear();
        (self.on, self.run, self.reached) = (false, None, None);
    }

    /// The log loaded a planet or moon as `number`.
    pub fn body(&mut self, number: &str, name: &str) {
        let Some(shard) = self.shard() else { return };
        let is = |known: &Known| matches!(known, Known::Named(n) if n == name);
        if shard.known.get(number).is_some_and(is) {
            return;
        }
        // The shard was set up anew: nothing learned of it holds.
        if shard.known.values().any(is) {
            shard.known.clear();
        }
        let known = Known::Named(name.to_owned());
        shard.known.insert(number.to_owned(), known);
        self.changed = true;
    }

    /// The player set a course to `to`, a number or a name.
    pub fn course(&mut self, at: i64, to: &str, ship: Option<&str>) {
        self.reached = None;
        self.courses.retain(|c| c.ship.as_deref() != ship);
        if is_number(to) {
            self.courses.push(Course {
                number: to.to_owned(),
                at,
                ship: ship.map(str::to_owned),
            });
        }
    }

    /// A frame of the telemetry.
    pub fn frame(&mut self, ms: i64, frame: &Frame) {
        let drive = (frame.vehicle.as_ref())
            .and_then(|v| v.quantum.as_ref())
            .filter(|q| q.state == QuantumState::Traveling);
        let Some(drive) = drive else {
            if let Some(run) = &mut self.run {
                run.on = false;
            }
            return;
        };
        let to = drive.destination.as_ref().map(|to| to.id.clone());
        match &mut self.run {
            Some(run) if run.on => {
                run.seen = ms;
                run.to = to.or(run.to.take());
            }
            run => {
                *run = Some(Run {
                    began: ms,
                    seen: ms,
                    on: true,
                    to,
                })
            }
        }
    }

    /// The drive of a `ship` arrived where its course went.
    pub fn arrived(&mut self, at: i64, ship: Option<&str>) {
        let same = |course: &Course| course.is_of(ship);
        let Some(n) = self.courses.iter().rposition(same) else {
            return;
        };
        let course = self.courses.remove(n);
        // The name of the last part of the way; one before it ended elsewhere.
        let named = (self.run.as_ref())
            .filter(|run| run.began > course.at && (at - run.seen).abs() < TOGETHER)
            .and_then(|run| run.to.clone());
        if let Some(name) = named {
            self.learn(&course.number, Known::Named(name));
        }
        self.reached = Some((course.number, at, Vec::new()));
    }

    /// The player came into an area.
    pub fn area(&mut self, at: i64, area: u32) {
        let Some((number, since, areas)) = &mut self.reached else {
            return;
        };
        if at - *since >= FOLLOWS {
            self.reached = None;
            return;
        }
        areas.push(area);
        let (number, near) = (number.clone(), Known::Near(areas.clone()));
        self.learn(&number, near);
    }

    /// `number` is as far away as that star map entry.
    pub fn far(&mut self, number: &str, entry: &str) {
        self.learn(number, Known::Far(entry.to_owned()));
    }

    fn learn(&mut self, number: &str, new: Known) {
        let Some(shard) = self.shard() else { return };
        let better = match (shard.known.get(number), &new) {
            (None, _) => true,
            (Some(Known::Near(was)), Known::Near(now)) => now.len() > was.len(),
            (Some(Known::Far(was)), Known::Far(now)) => now != was,
            (Some(Known::Near(_)), _) | (Some(Known::Far(_)), Known::Named(_)) => true,
            _ => false,
        };
        if better {
            shard.known.insert(number.to_owned(), new);
            self.changed = true;
        }
    }

    /// Where the course set in this `ship` goes, if that is known.
    pub fn bound(&self, ship: &str) -> Option<&Known> {
        let course = self.courses.iter().rfind(|c| c.is_of(Some(ship)))?;
        let shard = self.shards.last().filter(|_| self.on)?;
        shard.known.get(&course.number)
    }

    /// What a number is on whichever shard; `None` too when two do not agree.
    pub fn get(&self, number: &str) -> Option<&Known> {
        let mut all = self.shards.iter().filter_map(|s| s.known.get(number));
        let first = all.next()?;
        all.all(|k| k == first).then_some(first)
    }

    /// All of it, once there is something new.
    pub fn take_changed(&mut self) -> Option<Vec<Shard>> {
        std::mem::take(&mut self.changed).then(|| self.shards.clone())
    }
}

/// An entity id, not a name.
pub fn is_number(to: &str) -> bool {
    !to.is_empty() && to.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIP: &str = "Ship";
    const PATCH: &str = "930000000003";

    fn named(name: &str) -> Known {
        Known::Named(name.into())
    }

    fn on(shard: &str) -> Numbers {
        let mut numbers = Numbers::default();
        numbers.joined(0, shard);
        numbers
    }

    /// The drive runs from `began` to `ended`, s.
    fn run(numbers: &mut Numbers, began: i64, ended: i64, to: Option<&str>) {
        let mut frame: serde_json::Value =
            serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
        frame["vehicle"]["quantum"] = serde_json::json!({
            "state": "Traveling", "spool": 1.0, "calibration": 1.0,
            "destination": to.map(|id| serde_json::json!({ "id": id, "name": id })),
            "eta_s": 1.0, "remaining_m": 1.0,
        });
        let runs: Frame = serde_json::from_value(frame.clone()).unwrap();
        for s in began..=ended {
            numbers.frame(s * 1000, &runs);
        }
        frame["vehicle"]["quantum"]["state"] = "Idle".into();
        numbers.frame(ended * 1000 + 100, &serde_json::from_value(frame).unwrap());
    }

    #[test]
    fn a_station_is_known_from_the_second_jump_on() {
        let mut n = on("one");
        n.course(10_000, PATCH, Some(SHIP));
        assert_eq!(n.bound(SHIP), None);
        // The long part to its Lagrange point has no name, the hop has.
        run(&mut n, 20, 90, None);
        run(&mut n, 110, 113, Some("RR_P3_L3"));
        n.arrived(114_000, Some(SHIP));
        n.area(140_000, 7);
        n.course(200_000, PATCH, Some(SHIP));
        assert_eq!(n.bound(SHIP), Some(&named("RR_P3_L3")));
        assert_eq!(n.bound("Other"), None, "a ride in another ship");
        assert_eq!(n.get(PATCH), Some(&named("RR_P3_L3")));
    }

    #[test]
    fn a_stop_on_the_way_is_not_where_it_goes() {
        let mut n = on("one");
        n.course(10_000, PATCH, Some(SHIP));
        run(&mut n, 20, 90, Some("Stanton3"));
        run(&mut n, 110, 113, None);
        n.arrived(114_000, Some(SHIP));
        assert_eq!(n.get(PATCH), None);
    }

    #[test]
    fn without_telemetry_the_areas_say_it() {
        let mut n = on("one");
        n.course(10_000, PATCH, Some(SHIP));
        n.area(20_000, 1);
        n.arrived(100_000, Some("Other"));
        n.area(101_000, 2);
        assert_eq!(n.get(PATCH), None, "another ship's drive");
        n.arrived(102_000, Some(SHIP));
        n.area(103_000, 3);
        n.area(130_000, 4);
        n.area(300_000, 5);
        assert_eq!(n.get(PATCH), Some(&Known::Near(vec![3, 4])));
        // Less than that is not better, a name is.
        n.course(400_000, PATCH, Some(SHIP));
        run(&mut n, 410, 420, Some("RR_P3_L3"));
        n.arrived(421_000, Some(SHIP));
        assert_eq!(n.get(PATCH), Some(&named("RR_P3_L3")));
    }

    #[test]
    fn each_ship_of_a_crew_has_its_course() {
        let mut n = on("one");
        n.course(10_000, PATCH, Some(SHIP));
        n.course(10_000, "2", Some("Other"));
        n.far(PATCH, "patch");
        assert_eq!(n.bound(SHIP), Some(&Known::Far("patch".into())));
        assert_eq!(n.bound("Other"), None);
        n.arrived(20_000, Some(SHIP));
        n.area(21_000, 3);
        assert_eq!(
            n.get(PATCH),
            Some(&Known::Far("patch".into())),
            "surer than the area"
        );
        n.arrived(30_000, Some("Other"));
        n.area(31_000, 4);
        assert_eq!(n.get("2"), Some(&Known::Near(vec![4])));
        n.far("2", "two");
        assert_eq!(n.get("2"), Some(&Known::Far("two".into())));
    }

    #[test]
    fn a_shard_keeps_its_numbers_until_it_is_set_up_anew() {
        let mut n = on("one");
        n.body("1", "pyro3");
        n.course(1_000, PATCH, None);
        n.arrived(2_000, None);
        n.area(3_000, 3);
        assert!(n.take_changed().is_some());

        let mut later = on("two");
        later.remember(n.shards.clone());
        assert_eq!(later.get(PATCH), Some(&Known::Near(vec![3])));
        later.course(1_000, PATCH, None);
        assert_eq!(later.bound(SHIP), None, "it is one's, and this is two");
        later.joined(5_000, "one");
        later.body("1", "pyro3");
        later.course(6_000, PATCH, None);
        assert!(later.bound(SHIP).is_some());

        later.joined(7_000, "one");
        later.body("2", "pyro3");
        assert_eq!((later.get(PATCH), later.get("1")), (None, None));
        assert_eq!(later.get("2"), Some(&named("pyro3")));
    }

    #[test]
    fn a_number_two_shards_have_for_different_places_is_not_known() {
        let mut n = on("one");
        n.body("1", "pyro3");
        n.joined(1_000, "two");
        n.body("1", "pyro3");
        assert!(n.get("1").is_some());
        n.joined(2_000, "three");
        n.body("1", "nyx1");
        assert_eq!(n.get("1"), None);
    }

    #[test]
    fn it_is_filed_only_when_something_is_new() {
        let mut n = on("one");
        n.body("1", "pyro3");
        assert_eq!(n.take_changed().map(|s| s.len()), Some(1));
        n.body("1", "pyro3");
        n.course(1_000, "Orison_LOC", None);
        assert_eq!(n.take_changed(), None);
        n.left();
        n.body("2", "nyx1");
        assert_eq!(n.take_changed(), None);
    }
}
