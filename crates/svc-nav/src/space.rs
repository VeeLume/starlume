//! Where the ship is among the planets, the quantum jump it is on, and how
//! far its fuel still goes.
//!
//! The telemetry names the place one is in, not a position: out in space it
//! names none. So the place last named stands until the next one, a jump that
//! is over puts the ship where it went, and one broken off somewhere on the
//! line between. Where a jump goes the telemetry mostly does not say either;
//! then it is the one place that is as far away as the jump is long. The same
//! way a jump tells where it began, where that had no name.
//!
//! To a station at a Lagrange point (5.0) the way has two parts: the long one
//! ends at the point and has no name, a hop of some seconds then goes to the
//! station. Both are ways to the station.
//!
//! Positions are Gm from the star of a system, as the star map has them.

use std::collections::HashMap;

use sc_nav_geo::V3;
use serde::Serialize;
use svc_telemetry::{Frame, QuantumState};

/// A jump shorter than this could go to any of a planet's moons and
/// stations, Gm: without its name nobody knows which.
const TOLD_BY_LENGTH: f64 = 1.0;
/// A place is as far away as a jump is long give or take this, Gm,
const LENGTH_OFF: f64 = 0.03;
/// and one this exact is it, whatever else is about as far: the jumps seen to
/// Lagrange points were 0.0004 off at most.
const EXACT: f64 = 0.002;
/// The jumps of a way are as long together as the whole, give or take this.
const SUM: f64 = 0.005;
/// and places this near one another are one: a planet and what is at it.
const ONE_SPOT: f64 = 0.01;
/// A jump is over with less than this left, Gm.
const OVER: f64 = 0.002;
/// What a drive burns shows in the middle of a jump at least this long, Gm,
/// from this part of it on until so much is left: speeding up and slowing
/// down it burns less, for up to 9 Gm in all (a Galaxy on 5.0).
const LEARNS: f64 = 15.0;
const MIDDLE: f64 = 0.35;
/// What was measured like this is that near.
const MEASURED: f64 = 0.03;

/// A planet, moon or place of the star map.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its star map entry.
    pub id: String,
    pub system: String,
    /// Gm from the star.
    pub at: V3,
    /// The Lagrange or jump point it stands at: a long way to it ends there.
    pub point: Option<V3>,
    /// The body it is at.
    pub up: Option<String>,
    pub body: bool,
}

/// Every one of them, and what the game calls them.
#[derive(Debug, Default)]
pub struct Places {
    all: Vec<Place>,
    named: HashMap<String, usize>,
}

impl Places {
    /// `names`: the game's names in small letters, and the entries they mean.
    pub fn new(all: Vec<Place>, names: impl IntoIterator<Item = (String, String)>) -> Self {
        let by: HashMap<&str, usize> = (all.iter().enumerate())
            .map(|(n, s)| (s.id.as_str(), n))
            .collect();
        let named = (names.into_iter())
            .filter_map(|(name, id)| Some((name, *by.get(id.as_str())?)))
            .collect();
        Self { all, named }
    }

    /// By what the game calls it.
    pub fn get(&self, name: &str) -> Option<&Place> {
        Some(&self.all[*self.named.get(&name.to_ascii_lowercase())?])
    }

    /// By its star map entry.
    pub fn of(&self, id: &str) -> Option<&Place> {
        self.all.iter().find(|p| p.id == id)
    }

    pub(crate) fn of_system(&self, system: &str) -> impl Iterator<Item = &Place> {
        self.all.iter().filter(move |p| p.system == system)
    }

    /// The one place `far` from there; `None` when it could be several.
    fn as_far(&self, system: &str, from: V3, far: f64) -> Option<&Place> {
        let off = |s: &Place| s.off(from, far);
        let mut fit: Vec<&Place> = (self.all.iter())
            .filter(|s| s.system == system && off(s) < LENGTH_OFF)
            .collect();
        fit.sort_by(|a, b| off(a).total_cmp(&off(b)));
        let best = *fit.first()?;
        if off(best) < EXACT {
            fit.retain(|s| off(s) < EXACT);
        }
        (fit.iter().all(|s| gap(s.at, best.at) < ONE_SPOT))
            .then(|| fit.iter().find(|s| s.body).copied().unwrap_or(best))
    }

    /// The jumps of a way of `far` Gm to a place, Gm: straight there, or
    /// with a stop at its Lagrange point, or at the planet it or the place
    /// one is `at` belongs to.
    pub fn legs(&self, from: V3, at: Option<&Place>, to: &Place, far: f64) -> Vec<f64> {
        let mut stops: Vec<V3> = to.point.into_iter().collect();
        for end in [Some(to), at].into_iter().flatten() {
            let up = |of: &&Place| self.of(of.up.as_deref()?);
            let above = std::iter::successors(Some(end), up).skip(1).take(3);
            stops.extend(above.map(|body| body.at));
        }
        (stops.into_iter())
            .map(|stop| vec![gap(from, stop), gap(stop, to.at)])
            .find(|legs| (legs.iter().sum::<f64>() - far).abs() < SUM)
            .filter(|_| (gap(from, to.at) - far).abs() > SUM)
            .unwrap_or_else(|| vec![far])
    }
}

impl Place {
    /// How far the drive goes from there to it, Gm: by the point it is at.
    pub(crate) fn way(&self, from: V3) -> f64 {
        (self.point).map_or_else(|| gap(from, self.at), |p| gap(from, p) + gap(p, self.at))
    }

    /// How far a jump that long from there would miss it, Gm.
    fn off(&self, from: V3, far: f64) -> f64 {
        let miss = |at: V3| (gap(from, at) - far).abs();
        self.point.map_or(f64::INFINITY, miss).min(miss(self.at))
    }
}

fn gap(a: V3, b: V3) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// A quantum jump.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Jump {
    /// Star map entries; `None` where nobody knows.
    pub from: Option<String>,
    pub to: Option<String>,
    /// It ends at the Lagrange or jump point that place stands at, short of
    /// it: a hop to it follows.
    pub short: bool,
    /// Where the whole way goes, when that is somewhere else than `to`.
    pub goal: Option<String>,
    /// Gm from the star.
    pub start: Option<[f64; 3]>,
    pub end: Option<[f64; 3]>,
    /// How long it is, and what is left of it, Gm.
    pub all: f64,
    pub left: f64,
    /// Until it is over, s.
    pub arrival: Option<f64>,
}

/// Where the ship is in its system.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InSpace {
    pub system: Option<String>,
    /// The star map entry of the place one is at, or was last.
    pub place: Option<String>,
    /// Gm from the star.
    pub at: Option<[f64; 3]>,
    pub jump: Option<Jump>,
    /// What is in the quantum tank, 0 to 1.
    pub fuel: Option<f64>,
    /// How far that goes, Gm.
    pub range: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Space {
    system: Option<String>,
    place: Option<Place>,
    at: Option<V3>,
    /// The place the telemetry names.
    told: Option<Place>,
    jump: Option<Jump>,
    /// Where it goes.
    bound: Option<Place>,
    /// The drive was seen at rest: a jump that comes now is seen whole.
    rested: bool,
    /// How much was left and what was in the tank as its middle part began.
    middle: Option<(f64, f64)>,
    /// The ship's class name, and what is in its tank.
    class: String,
    fuel: Option<f64>,
    /// What part of its tank a ship burns per Gm: by the game data,
    stock: HashMap<String, Option<f64>>,
    /// and as its last long jump had it, with the drive that is fitted.
    burnt: HashMap<String, f64>,
    learned: bool,
}

impl Space {
    pub fn state(&self) -> InSpace {
        let stock = || self.stock.get(&self.class).copied().flatten();
        let burn = self.burnt.get(&self.class).copied().or_else(stock);
        InSpace {
            system: self.system.clone(),
            place: self.place.as_ref().map(|p| p.id.clone()),
            at: self.at,
            jump: self.jump.clone(),
            fuel: self.fuel,
            range: self.fuel.zip(burn).map(|(fuel, burn)| fuel / burn),
        }
    }

    /// The ship one flies, while nothing says what its drive needs.
    pub fn asks(&self) -> Option<&str> {
        (!self.class.is_empty() && !self.stock.contains_key(&self.class)).then_some(&self.class)
    }

    /// The class name of the ship one flies, or flew last.
    pub fn ship(&self) -> &str {
        &self.class
    }

    /// What part of its tank a ship burns per Gm with the drive it is sold
    /// with; `None`: the game data has none.
    pub fn stock(&mut self, class: String, burn: Option<f64>) {
        self.stock.insert(class, burn);
    }

    /// It has a drive fitted that burns so many times what the one it is sold
    /// with does.
    pub fn fitted(&mut self, class: &str, times: f64) {
        let Some(burn) = self.stock.get(class).copied().flatten() else {
            return;
        };
        let burn = burn * times;
        // What a jump measured is as good, if it was with this drive.
        let was = self.burnt.get(class);
        if was.is_none_or(|was| (was / burn - 1.0).abs() > MEASURED) {
            self.burnt.insert(class.to_owned(), burn);
            self.learned = true;
        }
    }

    /// As earlier sessions learned it.
    pub fn remember(&mut self, burnt: HashMap<String, f64>) {
        for (class, burn) in burnt {
            self.burnt.entry(class).or_insert(burn);
        }
    }

    /// All of it, once there is something new.
    pub fn take_learned(&mut self) -> Option<HashMap<String, f64>> {
        std::mem::take(&mut self.learned).then(|| self.burnt.clone())
    }

    /// The stream ended: the ship stands where it was.
    pub fn lose(&mut self) {
        self.rested = false;
        self.jump = None;
        self.told = None;
    }

    /// The jump is over, or was broken off.
    fn arrive(&mut self) {
        let (Some(jump), to) = (self.jump.take(), self.bound.take()) else {
            return;
        };
        self.middle = None;
        if jump.left > OVER.max(jump.all * 0.01) {
            self.place = None;
            self.at = jump.start.zip(jump.end).map(|(from, to)| {
                let left = jump.left / gap(from, to).max(jump.left);
                std::array::from_fn(|i| to[i] + (from[i] - to[i]) * left)
            });
        } else {
            // To an outpost it ends high over it: one is at its moon until
            // the telemetry says more. Nor does one know where a short jump
            // went that is told nowhere, only what it is still at.
            let near = (self.told.clone())
                .filter(|told| to.as_ref().is_none_or(|t| t.up.as_ref() == Some(&told.id)));
            self.be_at(near.or(to));
            if jump.short {
                self.at = jump.end;
            }
        }
    }

    /// What the drive burns, over the middle part of a long jump.
    fn learn(&mut self) {
        let (Some(jump), Some(fuel)) = (&self.jump, self.fuel) else {
            return;
        };
        let ends = jump.all * MIDDLE;
        if jump.all < LEARNS || jump.all - jump.left < ends {
            return;
        }
        let Some((left, full)) = self.middle else {
            self.middle = Some((jump.left, fuel));
            return;
        };
        if jump.left <= ends && left > ends {
            if fuel < full {
                let burn = (full - fuel) / (left - jump.left);
                self.burnt.insert(self.class.clone(), burn);
                self.learned = true;
            }
            // Once a jump.
            self.middle = Some((0.0, fuel));
        }
    }

    /// `goal`: the star map entry the course goes to, when it is known from
    /// elsewhere than the telemetry.
    pub fn frame(&mut self, places: &Places, frame: &Frame, goal: Option<&str>) {
        let hierarchy = (frame.actor.as_ref())
            .and_then(|a| a.location.as_ref())
            .map_or(&[][..], |l| &l.hierarchy);
        if let Some(system) = hierarchy.first() {
            let name = system.id.trim_end_matches("SolarSystem");
            if self.system.as_deref() != Some(name) {
                // Out of a jump point: nowhere there yet.
                if self.system.is_some() && self.jump.is_none() {
                    (self.place, self.at) = (None, None);
                }
                self.system = Some(name.to_owned());
            }
            let told = hierarchy.iter().rev().find_map(|p| places.get(&p.id));
            if told != self.told.as_ref() {
                self.told = told.cloned();
                if self.jump.is_none() && told.is_some() {
                    self.be_at(told.cloned());
                }
            }
        }
        let Some(vehicle) = &frame.vehicle else {
            return self.arrive();
        };
        if vehicle.class_name != self.class {
            (self.class, self.fuel) = (vehicle.class_name.clone(), None);
        }
        // Switched off it tells none, and still has it.
        let fuel = (vehicle.flight.as_ref()).and_then(|f| f.instruments.quantum_fuel);
        self.fuel = fuel.map(f64::from).or(self.fuel);
        let quantum = (vehicle.quantum.as_ref()).filter(|q| q.state == QuantumState::Traveling);
        let Some(quantum) = quantum else {
            self.rested = true;
            return self.arrive();
        };
        let Some(left) = quantum.remaining_m.map(|m| m / 1e9) else {
            return;
        };
        let named = (quantum.destination.as_ref()).and_then(|to| places.get(&to.id));
        let goal = goal.and_then(|id| places.of(id));
        if self.jump.is_none() {
            // Far enough away it is the goal, whatever else is as far.
            let fits = |to: &&Place| self.at.is_some_and(|at| to.off(at, left) < LENGTH_OFF);
            self.bound = (goal.filter(fits))
                .or_else(|| self.as_long(places, self.at?, left))
                .cloned();
            self.jump = Some(Jump {
                from: self.place.as_ref().map(|p| p.id.clone()),
                to: None,
                short: false,
                goal: None,
                start: self.at,
                end: None,
                all: left,
                left,
                arrival: None,
            });
        }
        if named.is_some() {
            self.bound = named.cloned();
        }
        let start = (self.jump.as_ref())
            .filter(|jump| self.rested && jump.start.is_none())
            .zip(self.bound.as_ref())
            .and_then(|(jump, to)| self.as_long(places, to.at, jump.all))
            .map(|from| (from.id.clone(), from.at));
        if let Some(jump) = &mut self.jump {
            if let Some((id, at)) = start {
                (jump.from, jump.start) = (Some(id), Some(at));
            }
            let point = (self.bound.as_ref())
                .filter(|_| named.is_none() && jump.all > TOLD_BY_LENGTH)
                .and_then(|to| to.point);
            jump.short = point.is_some();
            jump.to = self.bound.as_ref().map(|to| to.id.clone());
            jump.end = point.or(self.bound.as_ref().map(|to| to.at));
            jump.goal = (goal.map(|g| g.id.clone())).filter(|g| jump.to.as_ref() != Some(g));
            jump.left = left;
            jump.arrival = quantum.eta_s.map(f64::from);
        }
        self.learn();
    }

    /// The other end of a jump of that length.
    fn as_long<'a>(&self, places: &'a Places, one: V3, long: f64) -> Option<&'a Place> {
        (long > TOLD_BY_LENGTH)
            .then(|| places.as_far(self.system.as_deref()?, one, long))
            .flatten()
    }

    fn be_at(&mut self, place: Option<Place>) {
        self.at = place.as_ref().map(|p| p.at);
        self.place = place;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        let place = |id: &str, x: f64, up: Option<&str>| Place {
            id: id.into(),
            system: "One".into(),
            at: [x, 0.0, 0.0],
            point: (id == "stop").then_some([200.0, 0.0, 0.0]),
            up: up.map(str::to_owned),
            body: up.is_none(),
        };
        let all = vec![
            place("rock", 10.0, None),
            place("farm", 10.001, Some("rock")),
            place("ice", 40.0, None),
            place("dust", 90.0, None),
            place("stop", 200.015, Some("point")),
            // As far from the rock as the point is, on the other side.
            place("twin", -180.001, None),
            // About as far from the ice as the point is.
            place("base", -120.015, None),
        ];
        let names = ["rock", "farm", "ice", "dust", "stop", "twin", "base"];
        Places::new(all, names.map(|n| (format!("one_{n}"), n.to_owned())))
    }

    /// At `place`; `jump`: to where, how much is left, Gm.
    fn frame(place: &str, jump: Option<(Option<&str>, f64)>, fuel: f64) -> Frame {
        let mut frame: serde_json::Value =
            serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
        let named = |id: &str| serde_json::json!({ "id": id, "name": id });
        let hierarchy: Vec<_> = (["OneSolarSystem", place].iter())
            .filter(|p| !p.is_empty())
            .map(|p| named(p))
            .collect();
        frame["vehicle"]["class_name"] = "Ship".into();
        frame["vehicle"]["flight"]["instruments"]["quantum_fuel"] = fuel.into();
        frame["vehicle"]["quantum"] = match jump {
            Some((to, left)) => serde_json::json!({
                "state": "Traveling", "spool": 1.0, "calibration": 1.0,
                "destination": to.map(named), "eta_s": 60.0, "remaining_m": left * 1e9,
            }),
            None => serde_json::json!({
                "state": "Idle", "spool": 0.0, "calibration": 0.0,
                "destination": null, "eta_s": null, "remaining_m": null,
            }),
        };
        let mut frame: Frame = serde_json::from_value(frame).unwrap();
        let location = serde_json::json!({ "hierarchy": hierarchy, "armistice_zone": false });
        frame.actor.get_or_insert_default().location = serde_json::from_value(location).unwrap();
        frame
    }

    fn flown(frames: &[Frame]) -> Space {
        flown_to(None, frames)
    }

    fn flown_to(goal: Option<&str>, frames: &[Frame]) -> Space {
        let (places, mut space) = (places(), Space::default());
        for f in frames {
            space.frame(&places, f, goal);
        }
        space
    }

    #[test]
    fn a_place_stands_until_the_next() {
        let at = flown(&[frame("One_Rock", None, 1.0), frame("", None, 1.0)]).state();
        assert_eq!(at.place.as_deref(), Some("rock"));
        assert_eq!(at.at, Some([10.0, 0.0, 0.0]));
        assert_eq!(at.system.as_deref(), Some("One"));
    }

    #[test]
    fn a_jump_without_a_name_goes_where_it_is_long_enough_for() {
        let start = frame("One_Rock", None, 1.0);
        let space = flown(&[start.clone(), frame("One_Rock", Some((None, 29.999)), 1.0)]);
        let jump = space.state().jump.unwrap();
        assert_eq!(
            (jump.from.as_deref(), jump.to.as_deref()),
            (Some("rock"), Some("ice"))
        );
        // Nothing is so far away.
        let space = flown(&[start, frame("One_Rock", Some((None, 33.0)), 1.0)]);
        assert_eq!(space.state().jump.unwrap().to, None);
    }

    #[test]
    fn a_jump_from_nowhere_began_where_it_is_long_enough_from() {
        let began = |frames: &[Frame]| flown(frames).state().jump.unwrap().from;
        let jump = |left| frame("", Some((Some("One_Dust"), left)), 1.0);
        let rest = frame("", None, 1.0);
        assert_eq!(began(&[rest.clone(), jump(50.0)]).as_deref(), Some("ice"));
        assert_eq!(began(&[rest, jump(60.0)]), None);
        // Already under way: how long it is nobody knows.
        assert_eq!(began(&[jump(50.0)]), None);
    }

    #[test]
    fn to_a_station_at_a_point_both_parts_go_there() {
        let long = |left| frame("", Some((None, left)), 1.0);
        let hop = |left| frame("", Some((Some("One_Stop"), left)), 1.0);
        let rest = frame("", None, 1.0);
        // From the ice the base is about as far, the point exactly.
        let start = frame("One_Ice", None, 1.0);
        let mut way = vec![start, long(160.0)];
        let jump = flown(&way).state().jump.unwrap();
        assert_eq!((jump.to.as_deref(), jump.short), (Some("stop"), true));
        assert_eq!((jump.end, jump.goal), (Some([200.0, 0.0, 0.0]), None));
        way.extend([long(0.0), rest.clone()]);
        let at = flown(&way).state();
        assert_eq!(at.place.as_deref(), Some("stop"));
        assert_eq!(at.at, Some([200.0, 0.0, 0.0]), "it stands at the point");
        way.push(hop(0.015));
        let jump = flown(&way).state().jump.unwrap();
        assert_eq!((jump.to.as_deref(), jump.short), (Some("stop"), false));
        way.extend([hop(0.0), rest]);
        assert_eq!(flown(&way).state().at, Some([200.015, 0.0, 0.0]));
    }

    #[test]
    fn a_known_course_says_which_of_two_it_is() {
        let way = [
            frame("One_Rock", None, 1.0),
            frame("One_Rock", Some((None, 190.0)), 1.0),
        ];
        assert_eq!(flown(&way).state().jump.unwrap().to, None);
        let jump = flown_to(Some("stop"), &way).state().jump.unwrap();
        assert_eq!((jump.to.as_deref(), jump.goal), (Some("stop"), None));
        // The first part of the way there goes somewhere else.
        let way = [
            frame("One_Rock", None, 1.0),
            frame("One_Rock", Some((Some("One_Ice"), 30.0)), 1.0),
        ];
        let jump = flown_to(Some("stop"), &way).state().jump.unwrap();
        assert_eq!(jump.to.as_deref(), Some("ice"));
        assert_eq!(jump.goal.as_deref(), Some("stop"));
    }

    #[test]
    fn a_planet_goes_before_what_is_at_it() {
        let space = flown(&[
            frame("One_Ice", None, 1.0),
            frame("One_Ice", Some((None, 29.9992)), 1.0),
        ]);
        assert_eq!(space.state().jump.unwrap().to.as_deref(), Some("rock"));
    }

    #[test]
    fn a_way_to_a_moon_or_from_one_stops_at_the_planet() {
        let place = |id: &str, at: V3, up: Option<&str>| Place {
            id: id.into(),
            system: "One".into(),
            at,
            point: None,
            up: up.map(str::to_owned),
            body: true,
        };
        let far = place("far", [0.0, 50.0, 0.0], None);
        let moon = place("moon", [100.0, 0.3, 0.0], Some("planet"));
        let planet = place("planet", [100.0, 0.0, 0.0], None);
        let all = Places::new(vec![far.clone(), planet, moon.clone()], []);
        let (long, straight) = (gap(far.at, [100.0, 0.0, 0.0]), gap(far.at, moon.at));
        assert_eq!(all.legs(far.at, Some(&far), &moon, long + 0.3), [long, 0.3]);
        assert_eq!(
            all.legs(moon.at, Some(&moon), &far, long + 0.3),
            [0.3, long]
        );
        assert_eq!(all.legs(far.at, None, &moon, straight), [straight]);
        assert_eq!(all.legs(far.at, None, &moon, 7.0), [7.0]);
    }

    #[test]
    fn a_long_jump_ends_there_and_says_what_the_drive_burns() {
        let jump = |left, fuel| frame("", Some((Some("One_Dust"), left)), fuel);
        let mut space = flown(&[
            frame("One_Rock", None, 1.0),
            jump(80.0, 1.0),
            jump(50.0, 0.9),
            jump(26.0, 0.84),
            jump(0.0, 0.8),
            frame("", None, 0.8),
        ]);
        let at = space.state();
        assert_eq!((at.place.as_deref(), at.jump), (Some("dust"), None));
        assert!((at.range.unwrap() - 320.0).abs() < 0.01, "{:?}", at.range);
        assert_eq!(space.take_learned().map(|l| l.len()), Some(1));
        assert_eq!(space.take_learned(), None);
    }

    #[test]
    fn broken_off_it_is_on_the_way() {
        let at = flown(&[
            frame("One_Rock", None, 1.0),
            frame("One_Rock", Some((Some("One_Ice"), 30.0)), 1.0),
            frame("", Some((Some("One_Ice"), 20.0)), 0.9),
            frame("", None, 0.9),
        ])
        .state();
        assert_eq!((at.place, at.at), (None, Some([20.0, 0.0, 0.0])));
    }

    #[test]
    fn over_an_outpost_one_is_still_at_its_moon() {
        let jump = |left| frame("One_Rock", Some((Some("One_Farm"), left)), 1.0);
        let idle = frame("One_Rock", None, 1.0);
        let at = flown(&[idle.clone(), jump(0.001), jump(0.0), idle]).state();
        assert_eq!(at.place.as_deref(), Some("rock"));
    }

    #[test]
    fn a_short_jump_to_nowhere_leaves_one_where_it_says() {
        let idle = frame("One_Rock", None, 1.0);
        let jump = frame("One_Rock", Some((None, 0.0001)), 1.0);
        let at = flown(&[idle.clone(), jump, idle]).state();
        assert_eq!(at.place.as_deref(), Some("rock"));
    }

    #[test]
    fn the_range_goes_by_the_game_data_until_a_jump_shows_it() {
        let mut space = flown(&[frame("One_Rock", None, 0.5)]);
        assert_eq!((space.asks(), space.state().range), (Some("Ship"), None));
        space.stock("Ship".into(), Some(0.0025));
        assert_eq!((space.asks(), space.state().range), (None, Some(200.0)));
        space.remember(HashMap::from([("Ship".to_owned(), 0.002)]));
        assert_eq!(space.state().range, Some(250.0));
        space.fitted("Ship", 0.5);
        assert_eq!(space.state().range, Some(400.0));
    }
}
