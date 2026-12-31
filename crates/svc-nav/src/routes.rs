//! Where a course goes that was never flown: as far as its fuel says.
//!
//! With every course the log has what the drive will burn on the way, and
//! that is the way times what this drive burns per Gm: the six routes checked
//! (5.0) were 0.00002 Gm off. So there is one place it can be. What a drive
//! burns the game data says for the one a ship is sold with; another one
//! shows on the first way to a place that is known.

use std::collections::HashMap;

use sc_nav_geo::V3;

use crate::space::{Place, Places, Space};

/// A place is where the fuel says give or take this, Gm.
const OFF: f64 = 0.001;
/// Shorter ways are not straight ones: they go around a planet, Gm.
const STRAIGHT: f64 = 0.3;
/// Drives burn whole thousands per Gm; a way to a known place gives one of
/// them to this share of it, or the ship was not where it was thought to be.
const STEP: f64 = 1000.0;
const NEAR_STEP: f64 = 0.0003;

/// A route the log told.
#[derive(Debug)]
struct Route {
    number: String,
    ship: String,
    fuel: f64,
    system: String,
    from: V3,
}

#[derive(Debug, Default)]
pub struct Routes {
    last: Option<Route>,
    /// What ships burn per Gm: as they are sold,
    stock: HashMap<String, f64>,
    /// and as a way to a known place had it, with the drive that is fitted.
    burns: HashMap<String, f64>,
    learned: bool,
}

impl Routes {
    /// What the game data says a ship burns per Gm.
    pub fn stock(&mut self, ship: String, burns: f64) {
        self.stock.insert(ship, burns);
    }

    /// As earlier sessions learned it.
    pub fn remember(&mut self, burns: HashMap<String, f64>) {
        for (ship, burn) in burns {
            self.burns.entry(ship).or_insert(burn);
        }
    }

    /// All of it, once there is something new.
    pub fn take_learned(&mut self) -> Option<HashMap<String, f64>> {
        std::mem::take(&mut self.learned).then(|| self.burns.clone())
    }

    /// What the drive burns, known from elsewhere. Says how many times that is
    /// what the one the ship is sold with does.
    pub fn fitted(&mut self, ship: &str, burns: f64) -> Option<f64> {
        let burns = (burns / STEP).round() * STEP;
        if self.burns.get(ship).or(self.stock.get(ship)) != Some(&burns) {
            self.burns.insert(ship.to_owned(), burns);
            self.learned = true;
        }
        self.stock.get(ship).map(|stock| burns / stock)
    }

    /// The log has a route of a `ship` to `number`. Of another ship than the
    /// one that is flown nobody knows where it starts.
    pub fn route(&mut self, space: &Space, ship: &str, number: &str, fuel: f64) {
        let now = space.state();
        let from = now
            .at
            .filter(|_| now.jump.is_none() && space.ship() == ship);
        let Some((from, system)) = from.zip(now.system) else {
            return;
        };
        self.last = Some(Route {
            number: number.to_owned(),
            ship: ship.to_owned(),
            fuel,
            system,
            from,
        });
    }

    /// The number the last route goes to.
    pub fn to(&self) -> Option<&str> {
        self.last.as_ref().map(|route| route.number.as_str())
    }

    /// The one place it can be. Never a planet or moon: those numbers the log
    /// tells.
    pub fn place<'a>(&self, places: &'a Places) -> Option<&'a Place> {
        let route = self.last.as_ref()?;
        let burns = (self.burns.get(&route.ship)).or_else(|| self.stock.get(&route.ship))?;
        let far = route.fuel / burns;
        let mut fit = (places.of_system(&route.system))
            .filter(|p| !p.body && (p.way(route.from) - far).abs() < OFF);
        let place = fit.next().filter(|_| far > STRAIGHT)?;
        fit.next().is_none().then_some(place)
    }

    /// The last route went to that star map entry: the ship, and what its
    /// drive burns.
    pub fn went_to(&mut self, places: &Places, entry: &str) -> Option<(String, f64)> {
        let route = self.last.take()?;
        let place = places.of(entry).filter(|p| !p.body)?;
        let way = Some(place.way(route.from)).filter(|w| *w > STRAIGHT)?;
        let burns = route.fuel / way;
        let whole = (burns / STEP).round() * STEP;
        if whole <= 0.0 || (burns / whole - 1.0).abs() >= NEAR_STEP {
            return None;
        }
        self.learned |= self.burns.insert(route.ship.clone(), whole) != Some(whole);
        Some((route.ship, whole))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svc_telemetry::Frame;

    fn places() -> Places {
        let place = |id: &str, x: f64, point: Option<f64>, body: bool| Place {
            id: id.into(),
            system: "One".into(),
            at: [x, 0.0, 0.0],
            point: point.map(|x| [x, 0.0, 0.0]),
            up: None,
            body,
        };
        let all = vec![
            place("rock", 0.0, None, true),
            place("mine", 5.0, None, false),
            // Its Lagrange point is past it: there, and back again.
            place("stop", 20.0, Some(20.02), false),
            place("ice", 20.04, None, true),
            place("left", -30.0, None, false),
            place("right", 30.0, None, false),
        ];
        let names = ["rock", "mine", "stop", "ice", "left", "right"];
        Places::new(all, names.map(|n| (format!("one_{n}"), n.to_owned())))
    }

    /// A ship at a place.
    fn at(place: &str) -> Space {
        let mut frame: serde_json::Value =
            serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
        frame["vehicle"]["class_name"] = "Ship".into();
        let mut frame: Frame = serde_json::from_value(frame).unwrap();
        let inside = serde_json::json!([
            { "id": "OneSolarSystem", "name": "One" },
            { "id": format!("One_{place}"), "name": place },
        ]);
        let location = serde_json::json!({ "hierarchy": inside, "armistice_zone": false });
        frame.actor.get_or_insert_default().location = serde_json::from_value(location).unwrap();
        frame.vehicle.as_mut().unwrap().quantum = None;
        let mut space = Space::default();
        space.frame(&places(), &frame, None);
        space
    }

    fn goes(routes: &Routes) -> Option<String> {
        routes.place(&places()).map(|p| p.id.clone())
    }

    #[test]
    fn a_course_goes_as_far_as_its_fuel() {
        let mut routes = Routes::default();
        routes.stock("Ship".into(), 5000.0);
        let mut to = |from: &str, gm: f64| {
            routes.route(&at(from), "Ship", "1", gm * 5000.0);
            goes(&routes)
        };
        // By its point: 20.02 and 0.02 on. The planet beside it is no answer.
        assert_eq!(to("rock", 20.04).as_deref(), Some("stop"));
        assert_eq!(to("mine", 15.04).as_deref(), Some("stop"));
        assert_eq!(to("mine", 25.0).as_deref(), Some("right"));
        assert_eq!(to("mine", 24.9), None);
        assert_eq!(to("rock", 30.0), None, "two are as far");
    }

    #[test]
    fn only_the_ship_one_flies_is_known_to_start_there() {
        let mut routes = Routes::default();
        routes.stock("Other".into(), 5000.0);
        routes.route(&at("mine"), "Other", "1", 25.0 * 5000.0);
        assert_eq!((routes.to(), goes(&routes)), (None, None));
    }

    #[test]
    fn another_drive_shows_on_the_way_to_a_known_place() {
        let mut routes = Routes::default();
        routes.stock("Ship".into(), 5000.0);
        let route = |routes: &mut Routes, gm: f64| {
            routes.route(&at("mine"), "Ship", "1", gm * 21_000.0);
        };
        route(&mut routes, 25.0);
        assert_eq!(goes(&routes), None);
        // It was somewhere else, or a planet, whose middle nobody jumps to.
        routes.went_to(&places(), "stop");
        route(&mut routes, 15.04);
        routes.went_to(&places(), "ice");
        assert_eq!(routes.take_learned(), None);
        route(&mut routes, 25.0);
        routes.went_to(&places(), "right");
        assert_eq!(routes.take_learned().unwrap()["Ship"], 21_000.0);
        route(&mut routes, 15.04);
        assert_eq!(goes(&routes).as_deref(), Some("stop"));
        routes.went_to(&places(), "stop");
        assert_eq!(routes.take_learned(), None, "nothing new");
    }
}
