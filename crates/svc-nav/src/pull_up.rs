//! When to say "pull up": the ship is about to hit the ground hard, and what
//! is left is about what it needs to stop.
//!
//! It needs neither a position nor a target, only the height the ship
//! measures below it. That is the ground itself up to about 500 m; higher the
//! game repeats the height over sea level. Who comes down to land brakes
//! before this speaks.

use std::collections::VecDeque;

use sc_nav_geo::stopping_distance;
use svc_telemetry::{Frame, QuantumState};

use crate::{Ahead, G, LANDING};

/// Ground coming slower than this is no crash, m/s.
const HARD: f64 = 25.0;
/// Until one has heard it and pulled, s.
const REACT: f64 = 1.5;
/// What air of 1 kg/m³ takes off a metre a second, squared. An RSI Hermes
/// loses 0.00073 (measured on Pyro VI); other ships are not known yet, so
/// less is counted on.
const DRAG: f64 = 0.0004;
/// Air gets denser by the factor e every so many m down. Measured 8,500 on
/// Nyx I and about that from top to bottom on Pyro II and VI; on small moons
/// it is less, and the air there stops the ship a little sooner than this.
const DENSER: f64 = 8_500.0;
/// Leaving navigation mode takes the speed above the ship's combat speed off
/// far harder than the engines brake: recorded 285 m/s² and more, where they
/// alone gave 20 to 32. It is the last way out of a dive, so it counts, with
/// less than that; the combat speed is that of the fastest ships, m/s.
const DROP: f64 = 100.0;
const COMBAT: f64 = 250.0;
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
/// m/s², for a ship whose brakes are not known.
const BRAKES: f64 = 15.0;
/// The ground ahead counts where the position is known this well, m.
const KNOWN: f64 = 100.0;

/// The warning over a flight.
#[derive(Debug, Default)]
pub struct PullUp {
    /// When and how high over the ground, the last second.
    heights: VecDeque<(f64, f64)>,
    /// Too near since.
    near: Option<f64>,
    until: Option<f64>,
}

impl PullUp {
    /// One telemetry frame, received at `ms`; `brakes` in m/s². Whether to
    /// say it now.
    pub fn frame(&mut self, ms: i64, frame: &Frame, brakes: Option<f64>) -> bool {
        let vehicle = frame
            .vehicle
            .as_ref()
            .filter(|v| !(v.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling));
        let flight = vehicle.and_then(|v| v.flight.as_ref());
        let Some(flight) = flight.filter(|f| !f.landed) else {
            *self = Self::default();
            return false;
        };
        let i = &flight.instruments;
        self.height(
            ms as f64 / 1000.0,
            i.radar_altitude.map(f64::from),
            f64::from(i.vertical_speed),
            f64::from(i.speed),
            f64::from(i.atmospheric_density),
            brakes.unwrap_or(BRAKES),
        )
    }

    fn height(
        &mut self,
        t: f64,
        high: Option<f64>,
        vsi: f64,
        speed: f64,
        air: f64,
        brakes: f64,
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
        let ground = if high > SEA && coming > FAST {
            PEAKS
        } else {
            0.0
        };
        let near = coming > HARD && speed > HARD && !stops(high - ground, coming, air, brakes);
        if near {
            let since = *self.near.get_or_insert(t);
            if t - since >= SURE {
                self.until = Some(t + HOLD);
            }
        } else {
            self.near = None;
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

/// Whether a ship so high, m, sinking so fast, m/s, in air so dense, kg/m³,
/// can still stop above the ground.
fn stops(high: f64, sink: f64, air: f64, brakes: f64) -> bool {
    // The engines hold the ship up with what does not brake it.
    let brakes = (brakes - G).max(brakes * 0.3);
    if stopping_distance(sink, brakes, REACT) < high {
        return true;
    }
    let (mut left, mut sink, mut t) = (high, sink, 0.0);
    let step = 0.1;
    while left > 0.0 {
        let air = air * ((high - left) / DENSER).exp();
        let pull = match sink {
            _ if t < REACT => 0.0,
            s if s > COMBAT => brakes.max(DROP),
            _ => brakes,
        };
        let slower = air * DRAG * sink * sink + pull;
        sink -= slower * step;
        if sink <= 0.0 {
            return true;
        }
        left -= sink * step;
        t += step;
    }
    false
}

/// The ground ahead, where it is known: whether the ship at `speed` m/s flies
/// into it about as soon as it could stop.
pub fn into_it(ahead: &Ahead, speed: f64, sure: f64, brakes: Option<f64>) -> bool {
    let brakes = brakes.unwrap_or(BRAKES);
    let way = stopping_distance(speed, brakes, REACT);
    speed > LANDING && sure < KNOWN && ahead.hits.is_some_and(|far| far <= way)
}

#[cfg(test)]
mod tests {
    use super::*;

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
                air(high),
                20.0,
            ) {
                return Some(high);
            }
            high -= sink / 15.0;
        }
        None
    }

    #[test]
    fn it_speaks_while_there_is_still_time_to_stop() {
        // 100 m/s, 20 m/s² less one G: 490 m to stop and 150 m to react.
        let high = speaks(3_000.0, 100.0, |_| 0.0).unwrap();
        assert!((600.0..645.0).contains(&high), "{high}");
        assert_eq!(speaks(500.0, 20.0, |_| 0.0), None);
    }

    #[test]
    fn a_dive_on_a_moon_hears_it_kilometres_up() {
        // 1 km/s: 1.5 km to react, 4.7 km down to 250 m/s, 3.1 km to stop,
        // and mountains.
        let bare = speaks(80_000.0, 1_000.0, |_| 0.0).unwrap();
        assert!((10_300.0..10_900.0).contains(&bare), "{bare}");
        // As thin as on the moons recorded, the air hardly helps.
        let thin = |high: f64| 0.09 * (-high / 3_000.0).exp();
        let thin = speaks(80_000.0, 1_000.0, thin).unwrap();
        assert!((8_500.0..bare).contains(&thin), "{thin}");
    }

    #[test]
    fn thick_air_stops_the_ship_by_itself() {
        // Nose down into Pyro VI from the top of its air, as recorded.
        let mut p = PullUp::default();
        let (mut high, mut sink) = (31_000.0, 1_400.0);
        let mut said = Vec::new();
        for n in 0..2500 {
            let air = 3.0 * (-high / 8_500.0_f64).exp();
            if p.height(f64::from(n) / 15.0, Some(high), -sink, sink, air, 20.0) {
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
            p.height(t, Some(300.0 - 60.0 * t), 0.0, 120.0, 1.0, 20.0)
        });
        assert!(rises);
        let mut p = PullUp::default();
        let jumps = (0..60).any(|n| {
            let high = if n < 30 { 600.0 } else { 90.0 };
            p.height(f64::from(n) / 15.0, Some(high), 0.0, 120.0, 1.0, 20.0)
        });
        assert!(!jumps);
    }

    #[test]
    fn one_odd_frame_says_nothing() {
        let mut p = PullUp::default();
        let said = (0..30).any(|n| {
            let sink = if n == 20 { 200.0 } else { 0.0 };
            p.height(f64::from(n) / 15.0, Some(150.0), -sink, 100.0, 1.0, 20.0)
        });
        assert!(!said);
    }

    #[test]
    fn a_slope_ahead_counts_where_the_position_is_known() {
        let ahead = Ahead {
            step: 100.0,
            ground: Vec::new(),
            peaks: Vec::new(),
            ship: Vec::new(),
            hits: Some(500.0),
        };
        // 120 m/s: 360 m to stop and 180 m to react.
        assert!(into_it(&ahead, 120.0, 30.0, Some(20.0)));
        assert!(!into_it(&ahead, 120.0, 800.0, Some(20.0)));
        assert!(!into_it(&ahead, 100.0, 30.0, Some(20.0)));
    }
}
