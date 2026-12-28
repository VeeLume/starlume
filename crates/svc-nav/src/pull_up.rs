//! When to say "pull up": the ship is about to hit the ground hard, and what
//! is left is about what it needs to stop.
//!
//! It needs neither a position nor a target, only the height the ship
//! measures below it. That is the ground itself up to about 500 m; higher the
//! game repeats the height over sea level. Where the position is known and
//! the body's ground is at hand, the point where the ship would hit it
//! ([`Tracker::impact`](crate::Tracker::impact)) counts too, a mountain ahead
//! included. Who comes down to land brakes before this speaks.

use std::collections::VecDeque;

use svc_telemetry::{FlightMode, Frame, QuantumState};

use crate::braking::Air;
use crate::{ByHeight, Impact, Ship};

/// Ground coming slower than this is no crash, m/s.
const HARD: f64 = 25.0;
/// Until one has heard it and pulled, s,
const REACT: f64 = 2.0;
/// and until one has left navigation mode as well: in a recorded dive that
/// took 5 s from the first word.
const SWITCH: f64 = 4.0;
/// Out of navigation mode a ship above its combat speed slows far harder than
/// the engines brake, and less and less on the way down to it: by so much, 1/m,
/// times the square of what it is over, and no more than so many m/s². Seven
/// ships were recorded with 0.001 to 0.002 (a light one with more) and 150 to
/// 1,200; it is the last way out of a dive, so the weakest of them counts.
const EASE: f64 = 0.001;
const DROP: f64 = 150.0;
/// Higher than this the game gives the height over sea level, m, and faster
/// than this, m/s, mountains up to so high count, m.
const SEA: f64 = 500.0;
const FAST: f64 = 300.0;
const PEAKS: f64 = 1_500.0;
/// It holds for so long that a single odd frame says nothing, s,
const SURE: f64 = 0.12;
/// and says it this long at least, s.
const HOLD: f64 = 0.5;
/// How fast the ground comes is measured over so long, s.
const OVER: f64 = 1.05;
/// What the map said counts for so long, s,
const MAP: f64 = 0.8;
/// and it has to say it twice in a row.
const TWICE: u32 = 2;
/// The ship is looked ahead of for so long, s, and at least so far, m.
const REACH_S: f64 = 15.0;
const REACH: f64 = 2_000.0;

/// What to do first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// Leave navigation mode: nothing slows the ship down as hard.
    Combat,
    PullUp,
}

impl Call {
    /// What the ship in this frame needs first, once it is in danger.
    pub fn first(frame: &Frame, ship: &Ship) -> Self {
        let flight = frame.vehicle.as_ref().and_then(|v| v.flight.as_ref());
        let speed = flight.map_or(0.0, |f| f.instruments.speed);
        if navigates(frame) && leaving(f64::from(speed), ship) > ship.engines {
            Self::Combat
        } else {
            Self::PullUp
        }
    }
}

fn navigates(frame: &Frame) -> bool {
    let mode = (frame.vehicle.as_ref()).and_then(|v| v.master_mode.as_ref());
    mode.is_some_and(|m| m.mode == FlightMode::Navigation)
}

/// The warning over a flight.
#[derive(Debug, Default)]
pub struct PullUp {
    /// When and how high over the ground, the last second.
    heights: VecDeque<(f64, f64)>,
    /// Too near since.
    near: Option<f64>,
    until: Option<f64>,
    /// When the map was last asked, and how often in a row it said yes.
    map: Option<(f64, u32)>,
    /// In navigation mode at the last frame.
    nav: bool,
}

impl PullUp {
    /// One telemetry frame, received at `ms`, with what slows the ship and the
    /// air of the body it flies over. Whether to say it now.
    pub fn frame(&mut self, ms: i64, frame: &Frame, ship: &Ship, body: ByHeight) -> bool {
        let vehicle = frame
            .vehicle
            .as_ref()
            .filter(|v| !(v.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling));
        let flight = vehicle.and_then(|v| v.flight.as_ref());
        let Some(flight) = flight.filter(|f| !f.landed) else {
            *self = Self::default();
            return false;
        };
        self.nav = navigates(frame);
        let i = &flight.instruments;
        let radar = i.radar_altitude.map(f64::from);
        let altitude = i.altitude.map(f64::from).or(radar).unwrap_or(0.0);
        self.height(
            ms as f64 / 1000.0,
            radar,
            f64::from(i.vertical_speed),
            f64::from(i.speed),
            Air::new(altitude, f64::from(i.atmospheric_density), body),
            ship,
        )
    }

    /// How far ahead to look for the ground at so many m/s, m.
    pub fn reach(speed: f64) -> f64 {
        (speed * REACH_S).max(REACH)
    }

    /// The map at `ms`: where the ship would hit the ground, `None` where it
    /// does not within [`PullUp::reach`].
    pub fn mapped(&mut self, ms: i64, impact: Option<&Impact>, ship: &Ship, body: ByHeight) {
        let near = impact.is_some_and(|i| {
            let air = Air::new(i.altitude, i.air, body);
            let air = |way: f64| air.below(way * i.down);
            i.hard > HARD && !stops(i.way, i.speed, i.down, air, ship, self.nav)
        });
        let before = self.map.map_or(0, |m| m.1);
        self.map = Some((ms as f64 / 1000.0, if near { before + 1 } else { 0 }));
    }

    fn height(
        &mut self,
        t: f64,
        high: Option<f64>,
        vsi: f64,
        speed: f64,
        air: Air,
        ship: &Ship,
    ) -> bool {
        let Some(high) = high else {
            *self = Self::default();
            return false;
        };
        if self
            .heights
            .back()
            .is_some_and(|b| !(0.0..1.0).contains(&(t - b.0)))
        {
            *self = Self::default();
        }
        while self.heights.front().is_some_and(|h| t - h.0 > OVER) {
            self.heights.pop_front();
        }
        self.heights.push_back((t, high));
        // Rising ground comes faster than the ship sinks.
        let coming = self.coming().unwrap_or(0.0).max(-vsi);
        let map = (self.map).filter(|m| (0.0..MAP).contains(&(t - m.0)));
        let ground = if high > SEA && coming > FAST {
            PEAKS
        } else {
            0.0
        };
        // So high the map knows better where the ground is.
        let near = !(map.is_some() && high > SEA)
            && coming > HARD
            && speed > HARD
            && !stops(
                high - ground,
                coming,
                1.0,
                |way| air.below(way),
                ship,
                self.nav,
            );
        if near {
            let since = *self.near.get_or_insert(t);
            if t - since >= SURE {
                self.until = Some(t + HOLD);
            }
        } else {
            self.near = None;
        }
        if map.is_some_and(|m| m.1 >= TWICE) {
            self.until = Some(t + HOLD);
        }
        self.until.is_some_and(|u| t < u)
    }

    /// How fast the ground comes, m/s: `None` where it jumps, as over a
    /// boulder or where the game changes from one height to the other.
    fn coming(&self) -> Option<f64> {
        let (first, last) = (self.heights.front()?, self.heights.back()?);
        let took = last.0 - first.0;
        if took < 0.6 {
            return None;
        }
        let rate = (first.1 - last.1) / took;
        let steady = (self.heights.iter().zip(self.heights.iter().skip(1)))
            .all(|(a, b)| (a.1 - b.1) >= 0.4 * rate * (b.0 - a.0));
        steady.then_some(rate)
    }
}

/// How hard a ship at so many m/s slows out of navigation mode, m/s².
fn leaving(speed: f64, ship: &Ship) -> f64 {
    (EASE * (speed - ship.combat).max(0.0).powi(2)).min(DROP)
}

/// Whether a ship at so many m/s can still stop short of the ground so far, m,
/// ahead of it; `down` of the way goes down, `air` has the density so many m
/// on. `nav`: it has to leave navigation mode first.
fn stops(
    far: f64,
    speed: f64,
    down: f64,
    air: impl Fn(f64) -> f64,
    ship: &Ship,
    nav: bool,
) -> bool {
    let pull = |speed: f64, dense: f64| ship.pull(dense, down).max(leaving(speed, ship));
    let react = if nav && leaving(speed, ship) > ship.engines {
        SWITCH
    } else {
        REACT
    };
    ship.stopping(speed, react, far, air, pull).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 m/s², always as strong, with the drag of an RSI Hermes.
    const SHIP: Ship = Ship {
        engines: 20.0,
        up: 20.0,
        ahead: 30.0,
        top: 1_000.0,
        combat: 250.0,
        drag: 0.000_73,
        left: [1.0; 9],
        dense: 1.0,
    };

    /// So dense here, and denser further down as on most planets.
    fn thick(air: f64) -> Air<'static> {
        Air::new(0.0, air, None)
    }

    /// Straight down at 15 frames a second, air as dense as `air` says at a
    /// height; how high it is when it first speaks.
    fn speaks(mut high: f64, sink: f64, air: impl Fn(f64) -> f64) -> Option<f64> {
        let mut p = PullUp::default();
        for n in 0..3000 {
            if high <= 0.0 {
                return None;
            }
            if p.height(
                f64::from(n) / 15.0,
                Some(high),
                -sink,
                sink,
                thick(air(high)),
                &SHIP,
            ) {
                return Some(high);
            }
            high -= sink / 15.0;
        }
        None
    }

    #[test]
    fn it_speaks_while_there_is_still_time_to_stop() {
        // 100 m/s, 20 m/s² less a fifth: 312 m to stop and 200 m to react.
        let high = speaks(3_000.0, 100.0, |_| 0.0).unwrap();
        assert!((480.0..518.0).contains(&high), "{high}");
        assert_eq!(speaks(500.0, 20.0, |_| 0.0), None);
    }

    #[test]
    fn a_dive_on_a_moon_hears_it_kilometres_up() {
        // 1 km/s: 2 km to react, 5.5 km out of navigation mode, 3 km to
        // stop, and mountains.
        let bare = speaks(80_000.0, 1_000.0, |_| 0.0).unwrap();
        assert!((11_800.0..12_500.0).contains(&bare), "{bare}");
        // As thin as on the moons recorded, the air hardly helps.
        let thin = |high: f64| 0.09 * (-high / 3_000.0).exp();
        let thin = speaks(80_000.0, 1_000.0, thin).unwrap();
        assert!((8_500.0..bare).contains(&thin), "{thin}");
    }

    #[test]
    fn a_dive_in_navigation_mode_leaves_time_to_switch() {
        // An RSI Hermes as it dived on a moon. Told at 5 km ahead of the
        // ground it left navigation mode 4 to 5 s later and scraped it.
        let hermes = Ship {
            engines: 24.4,
            up: 19.6,
            combat: 180.0,
            ..SHIP
        };
        let says = |way: f64, speed: f64, nav: bool| {
            let mut p = PullUp {
                nav,
                ..PullUp::default()
            };
            let hit = Impact {
                at: [0.0; 3],
                way,
                speed,
                hard: 0.69 * speed,
                down: 0.69,
                altitude: 264.0 + way * 0.69,
                air: 0.02,
            };
            p.mapped(0, Some(&hit), &hermes, None);
            p.map.unwrap().1 > 0
        };
        assert!(says(6_500.0, 690.0, true));
        assert!(!says(9_000.0, 690.0, true));
        // Out of the mode already it is closer.
        assert!(!says(6_500.0, 690.0, false));
        // At its top speed, further out.
        assert!(says(10_500.0, 1_200.0, true) && !says(14_000.0, 1_200.0, true));
    }

    #[test]
    fn thick_air_stops_the_ship_by_itself() {
        // Nose down into Pyro VI from the top of its air, as recorded.
        let mut p = PullUp::default();
        let (mut high, mut sink) = (31_000.0, 1_400.0);
        let mut said = Vec::new();
        for n in 0..2500 {
            let air = 3.0 * (-high / 8_500.0_f64).exp();
            if p.height(
                f64::from(n) / 15.0,
                Some(high),
                -sink,
                sink,
                thick(air),
                &SHIP,
            ) {
                said.push(high);
            }
            sink += (20.6 - 0.00073 * air * sink * sink) / 15.0;
            high -= sink / 15.0;
            if high < 0.0 {
                break;
            }
        }
        assert!(
            !said.is_empty() && said.iter().all(|h| *h < 1_000.0),
            "{said:?}"
        );
    }

    #[test]
    fn rising_ground_counts_and_a_jump_does_not() {
        // Level, and the ground rises by 60 m/s.
        let mut p = PullUp::default();
        let rises = (0..60).any(|n| {
            let t = f64::from(n) / 15.0;
            p.height(t, Some(300.0 - 60.0 * t), 0.0, 120.0, thick(1.0), &SHIP)
        });
        assert!(rises);
        let mut p = PullUp::default();
        let jumps = (0..60).any(|n| {
            let high = if n < 30 { 600.0 } else { 90.0 };
            p.height(
                f64::from(n) / 15.0,
                Some(high),
                0.0,
                120.0,
                thick(1.0),
                &SHIP,
            )
        });
        assert!(!jumps);
    }

    #[test]
    fn one_odd_frame_says_nothing() {
        let mut p = PullUp::default();
        let said = (0..30).any(|n| {
            let sink = if n == 20 { 200.0 } else { 0.0 };
            p.height(
                f64::from(n) / 15.0,
                Some(150.0),
                -sink,
                100.0,
                thick(1.0),
                &SHIP,
            )
        });
        assert!(!said);
    }

    #[test]
    fn out_of_navigation_mode_comes_first_while_it_helps() {
        let mut frame: Frame = serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
        let mut call = |mode: FlightMode, speed: f32| {
            let vehicle = frame.vehicle.as_mut().unwrap();
            vehicle.master_mode.as_mut().unwrap().mode = mode;
            vehicle.flight.as_mut().unwrap().instruments.speed = speed;
            Call::first(&frame, &SHIP)
        };
        assert_eq!(call(FlightMode::Navigation, 900.0), Call::Combat);
        // Already leaving it, or too slow for it to help.
        assert_eq!(call(FlightMode::Scm, 900.0), Call::PullUp);
        assert_eq!(call(FlightMode::Navigation, 200.0), Call::PullUp);
    }

    #[test]
    fn a_mountain_ahead_counts_where_the_map_has_it() {
        // Level at 200 m/s, and 200 m below the ship.
        let hit = |way: f64, hard: f64| Impact {
            at: [0.0; 3],
            way,
            speed: 200.0,
            hard,
            down: 0.0,
            altitude: 200.0,
            air: 0.0,
        };
        // 400 m to react, 1 km to stop.
        let says = |i: Option<Impact>| {
            let mut p = PullUp::default();
            (0..30).any(|n: i32| {
                if n % 3 == 0 {
                    p.mapped(i64::from(n) * 67, i.as_ref(), &SHIP, None);
                }
                p.height(
                    f64::from(n) * 0.067,
                    Some(200.0),
                    0.0,
                    200.0,
                    thick(1.0),
                    &SHIP,
                )
            })
        };
        assert!(says(Some(hit(1_350.0, 90.0))));
        assert!(!says(Some(hit(1_450.0, 90.0))));
        // Air in between helps.
        let thick = Impact {
            air: 1.0,
            ..hit(1_250.0, 90.0)
        };
        assert!(!says(Some(thick)));
        // Skimming the ground is no crash.
        assert!(!says(Some(hit(1_250.0, 10.0))));
        assert!(!says(None));
    }

    #[test]
    fn high_up_the_map_knows_better() {
        // Down at 120 m/s, 700 m over sea level, over a deep valley.
        let says = |map: bool| {
            let mut p = PullUp::default();
            (0..18).any(|n: i32| {
                let t = f64::from(n) * 0.067;
                if map {
                    p.mapped(i64::from(n) * 67, None, &SHIP, None);
                }
                p.height(t, Some(700.0 - 120.0 * t), -120.0, 120.0, thick(0.0), &SHIP)
            })
        };
        assert!(says(false) && !says(true));
    }
}
