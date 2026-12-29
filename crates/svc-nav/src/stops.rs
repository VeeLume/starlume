//! How far a ship flies until it stands, whichever way it flies: nose first
//! the retros brake it, tail first the main engines. The game data has what
//! the engines push without load and at full power; what they really do now
//! the g-meter shows.

use svc_telemetry::{Frame, QuantumState};

use crate::Ship;

const G: f64 = 9.80665;
/// A push is held steady for so long to count, ms, within this part of it.
const HELD: i64 = 500;
const STEADY: f64 = 0.002;
/// Frames further apart, ms, do not belong together.
const PAUSE: i64 = 300;
/// The speed changes as the g-meter says, give or take this part: the ship
/// flies along the way it pushes, and no body pulls at it.
const ALONG: f64 = 0.03;
/// A push ahead and one back belong together for so long, ms, and are weaker
/// than the data by the same, give or take this part.
const PAIR: i64 = 180_000;
const SAME: f64 = 0.003;
/// The softest push that counts, g.
const SOFT: f64 = 0.3;
/// Denser air slows a ship too, kg/m³.
const VACUUM: f64 = 1e-6;
/// How much weaker than its data a ship can be: less is a mistake, and so is
/// more.
const WEAKER: std::ops::Range<f64> = 0.8..4.0;
/// Further than this it does not say, m.
const FAR: f64 = 1e7;

/// What the engines push, without boost and in vacuum, m/s².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thrust {
    pub ahead: f64,
    pub back: f64,
    pub left: f64,
    pub right: f64,
    pub up: f64,
    pub down: f64,
}

/// How far the ship flies until it stands, m, by the side it flies ahead with.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stops {
    pub nose: f64,
    pub tail: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// A push held steady.
#[derive(Debug, Clone, Copy)]
struct Push {
    since: i64,
    last: i64,
    /// m/s, as it began.
    speed: f64,
    g: f64,
}

/// How much weaker the ship is than its data, by its load and its power.
///
/// Recorded on 5.0: ahead and back it is weaker by the same, on eight ships
/// within 0.3 %. A MOTH got weaker with every box, all ships by fixed steps
/// at times (1.29 and 1.73), which nothing in the stream explains.
#[derive(Debug, Default)]
pub struct Load {
    ship: String,
    push: Option<Push>,
    /// The last steady push ahead and back: when, ms, and how hard, m/s².
    ahead: Option<(i64, f64)>,
    back: Option<(i64, f64)>,
    weaker: Option<f64>,
}

impl Load {
    pub fn frame(&mut self, ms: i64, frame: &Frame, data: &Thrust) {
        let Some(vehicle) = frame.vehicle.as_ref() else {
            self.push = None;
            return;
        };
        if self.ship != vehicle.class_name {
            *self = Self {
                ship: vehicle.class_name.clone(),
                ..Self::default()
            };
        }
        let jumps = (vehicle.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling);
        let pushes = (vehicle.flight.as_ref())
            .filter(|f| !jumps && !f.landed)
            .map(|f| f.instruments)
            .filter(|i| f64::from(i.atmospheric_density) < VACUUM && i.boost.output <= 0.0)
            .and_then(|i| Some((f64::from(i.g_meter?.current), f64::from(i.speed))))
            .filter(|(g, _)| *g > SOFT);
        let Some((g, speed)) = pushes else {
            self.push = None;
            return;
        };
        let goes_on =
            |p: &Push| (1..PAUSE).contains(&(ms - p.last)) && (g / p.g - 1.0).abs() < STEADY;
        let Some(push) = self.push.as_mut().filter(|p| goes_on(p)) else {
            self.push = Some(Push {
                since: ms,
                last: ms,
                speed,
                g,
            });
            return;
        };
        push.last = ms;
        if ms - push.since < HELD {
            return;
        }
        let hard = push.g * G;
        let faster = (speed - push.speed) / ((ms - push.since) as f64 / 1000.0);
        if (faster.abs() / hard - 1.0).abs() > ALONG {
            return;
        }
        *(if faster > 0.0 {
            &mut self.ahead
        } else {
            &mut self.back
        }) = Some((ms, hard));
        if let Some((ahead, back)) = self.ahead.zip(self.back)
            && (ahead.0 - back.0).abs() < PAIR
        {
            let (one, two) = (data.ahead / ahead.1, data.back / back.1);
            if (one / two - 1.0).abs() < SAME && WEAKER.contains(&one) {
                self.weaker = Some((one + two) / 2.0);
            }
        }
    }

    /// 1: as strong as the data say, also while nothing shows it.
    pub fn weaker(&self) -> f64 {
        self.weaker.unwrap_or(1.0)
    }
}

impl Thrust {
    /// Without boost, from so many m/s, in air so dense all the way. What
    /// slows a ship in air is known nose first: it stops sooner sideways.
    pub fn stops(&self, ship: &Ship, weaker: f64, speed: f64, air: f64) -> Stops {
        let way = |push: f64| {
            let push = push / weaker;
            if air < VACUUM {
                return (speed * speed / (2.0 * push)).min(FAR);
            }
            let pull = |_: f64, air: f64| push * ship.left_in(air);
            (ship.stopping(speed, 0.0, FAR, |_| air, pull)).unwrap_or(FAR)
        };
        Stops {
            nose: way(self.back),
            tail: way(self.ahead),
            left: way(self.right),
            right: way(self.left),
            top: way(self.down),
            bottom: way(self.up),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: Thrust = Thrust {
        ahead: 50.0,
        back: 20.0,
        left: 25.0,
        right: 25.0,
        up: 30.0,
        down: 10.0,
    };

    struct Flight {
        load: Load,
        ms: i64,
        speed: f64,
    }

    impl Flight {
        fn new() -> Self {
            Self {
                load: Load::default(),
                ms: 0,
                speed: 500.0,
            }
        }

        /// A second of it: the g-meter shows `felt` while it gets faster by
        /// `faster`, m/s².
        fn flies(&mut self, ship: &str, felt: f64, faster: f64) {
            for _ in 0..20 {
                self.ms += 50;
                self.speed += faster * 0.05;
                let mut frame: serde_json::Value =
                    serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
                frame["vehicle"]["class_name"] = ship.into();
                frame["vehicle"]["flight"]["landed"] = false.into();
                frame["vehicle"]["quantum"]["state"] = "Idle".into();
                let i = &mut frame["vehicle"]["flight"]["instruments"];
                i["speed"] = self.speed.into();
                i["g_meter"]["current"] = (felt / G).into();
                let frame = serde_json::from_value(frame).unwrap();
                self.load.frame(self.ms, &frame, &DATA);
            }
        }
    }

    #[test]
    fn a_push_ahead_and_one_back_tell_the_load() {
        let mut f = Flight::new();
        f.flies("Ship", 40.0, 40.0);
        assert_eq!(f.load.weaker(), 1.0, "one alone could be half a push");
        f.flies("Ship", 16.0, -16.0);
        assert!((f.load.weaker() - 1.25).abs() < 1e-3);
        // Boxes come on board.
        f.flies("Ship", 10.0, -10.0);
        f.flies("Ship", 25.0, 25.0);
        assert!((f.load.weaker() - 2.0).abs() < 1e-3);
        f.flies("Other", 0.0, 0.0);
        assert_eq!(f.load.weaker(), 1.0);
    }

    #[test]
    fn what_is_no_push_along_the_way_tells_nothing() {
        let mut f = Flight::new();
        // Sideways, and held up by its engines.
        f.flies("Ship", 40.0, 5.0);
        f.flies("Ship", 16.0, -9.0);
        assert_eq!(f.load.weaker(), 1.0);
        // Weaker by different parts: one was not all it has.
        f.flies("Ship", 40.0, 40.0);
        f.flies("Ship", 12.0, -12.0);
        assert_eq!(f.load.weaker(), 1.0);
    }

    #[test]
    fn it_stops_by_the_engines_on_that_side() {
        let ship = Ship::default();
        let stops = DATA.stops(&ship, 1.0, 100.0, 0.0);
        assert_eq!((stops.nose, stops.tail), (250.0, 100.0));
        assert_eq!((stops.left, stops.right), (200.0, 200.0));
        assert!((stops.top, stops.bottom) == (500.0, 5_000.0 / 30.0));
        assert_eq!(DATA.stops(&ship, 2.0, 100.0, 0.0).nose, 500.0);
    }

    #[test]
    fn air_takes_from_the_engines_and_slows_the_ship() {
        let ship = Ship::default();
        let slow = DATA.stops(&ship, 1.0, 50.0, 1.2).nose;
        assert!(slow > 62.5, "{slow}");
        let fast = DATA.stops(&ship, 1.0, 900.0, 1.2).nose;
        assert!(fast < 900.0 * 900.0 / 40.0, "{fast}");
    }
}
