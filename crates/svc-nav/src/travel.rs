//! How high to fly: thin air lets a ship fly faster, and climbing there takes
//! time. All from the game's data; recorded flights only check it.
//!
//! The push of the main engines ahead, less what the air leaves of it,
//! against the drag gives the top speed in air: 170 m/s times the root of
//! 1 / density for an RSI Hermes, and 168 to 172 were flown. A climb costs
//! the gravity on top (15,600 for density times speed², not 29,500). A
//! descent gains nothing from it: the ship's own hover holds it.

use serde::Serialize;

use crate::braking::{Air, ByHeight, Ship};

/// Fast enough: this share of the ship's top speed.
const FAST: f64 = 0.9;
/// Air goes no higher than this, m; it is looked through in steps of this.
const HIGHEST: f64 = 100_000.0;
const LAYER: f64 = 250.0;
/// So many heights are tried,
const HEIGHTS: usize = 36;
/// with climbs and descents so steep. No steeper down: one has to brake.
const CLIMBS: [f64; 4] = [10.0, 20.0, 35.0, 60.0];
const DESCENTS: [f64; 3] = [8.0, 15.0, 30.0];
/// A leg of the way is summed up in so many parts.
const PARTS: usize = 24;
/// m/s²: what a climb straight up costs. The planets have about this much,
/// the moons less.
const GRAVITY: f64 = 9.806_65;
/// Slower than this up a climb is none, m/s.
const CRAWL: f64 = 20.0;
/// Another height has to be faster by this share to be worth it,
const WORTH: f64 = 0.03;
/// and by so many s.
const WORTH_S: f64 = 3.0;
/// One is told so long before to go down, s.
const AHEAD: f64 = 5.0;

/// The height to travel at.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Height {
    /// Over the body's radius, m, as the ship's own altitude is.
    pub high: f64,
    pub go: Go,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Go {
    Up,
    /// Where the ship is, it is as fast.
    Stay,
    Down,
    /// To the target: `high` is where that is.
    Land,
}

/// What is left of the way. Heights are m over the body's radius.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Trip {
    pub from: f64,
    pub to: f64,
    /// Along the ground, m.
    pub distance: f64,
    /// Now, m/s.
    pub speed: f64,
    /// No lower on the way: there is ground.
    pub floor: f64,
    pub radius: f64,
}

/// One leg: from a height to another, so far along the ground.
struct Leg {
    from: f64,
    to: f64,
    along: f64,
}

/// The fastest a ship flies level in air so dense, m/s.
fn level(ship: &Ship, air: f64) -> f64 {
    let push = ship.ahead * ship.left_in(air);
    (push / (ship.drag * air).max(1e-12)).sqrt().min(ship.top)
}

/// The lowest height at which the air hardly slows the ship any more, m, by
/// the density at a height. `None` where it does not on the ground either.
pub(crate) fn thin(ship: &Ship, air: impl Fn(f64) -> f64) -> Option<f64> {
    let fast = |high: f64| level(ship, air(high)) >= ship.top * FAST;
    if fast(0.0) {
        return None;
    }
    let layers = (HIGHEST / LAYER) as usize;
    let high = (1..=layers).map(|n| n as f64 * LAYER).find(|h| fast(*h))?;
    Some(round(high))
}

/// Without a target: the height over which the body's air hardly slows the
/// ship, while it is lower than that. `here` is the air it measures.
pub fn cruise(ship: &Ship, altitude: f64, here: f64, body: ByHeight) -> Option<Height> {
    body?;
    let air = Air::new(altitude, here, body);
    let high = thin(ship, |h| air.at(h))?;
    (altitude < high * 0.97).then_some(Height { high, go: Go::Up })
}

/// To what one flies by: 500 m, and 1 km from 10 km on.
fn round(high: f64) -> f64 {
    let to = if high < 10_000.0 { 500.0 } else { 1_000.0 };
    (high / to).ceil() * to
}

/// How long the legs take, s. `None`: the ship does not get up there.
fn time(ship: &Ship, air: &Air, trip: &Trip, legs: &[Leg]) -> Option<f64> {
    // (length, density, how much of it goes up)
    let mut parts = [(0.0, 0.0, 0.0); PARTS * 3];
    let mut n = 0;
    for leg in legs {
        let rise = (leg.to - leg.from) / PARTS as f64;
        for i in 0..PARTS {
            let high = leg.from + rise * (i as f64 + 0.5);
            let along = leg.along / PARTS as f64 * (1.0 + high / trip.radius);
            let length = along.hypot(rise).max(0.01);
            parts[n] = (length, air.at(high), rise / length);
            n += 1;
        }
    }
    let parts = &parts[..n];
    // The speed's square after each part: first how fast the engines get it,
    let most = ship.top * ship.top;
    let mut fast = [0.0; PARTS * 3 + 1];
    fast[0] = trip.speed * trip.speed;
    for (i, &(length, dense, up)) in parts.iter().enumerate() {
        let push = ship.ahead * ship.left_in(dense) - GRAVITY * up.max(0.0);
        let drag = ship.drag * dense;
        let end = push / drag.max(1e-9);
        if up > 0.0 && end < CRAWL * CRAWL {
            return None;
        }
        fast[i + 1] = (end + (fast[i] - end) * (-2.0 * drag * length).exp()).clamp(1.0, most);
    }
    // then how fast it may be to stand at the end.
    let mut may = 0.0;
    let mut took = 0.0;
    for (i, &(length, dense, up)) in parts.iter().enumerate().rev() {
        let end = f64::min(fast[i + 1], may);
        let (brakes, drag) = (ship.pull(dense, -up), (ship.drag * dense).max(1e-9));
        may = (end + brakes / drag) * (2.0 * drag * length).min(60.0).exp() - brakes / drag;
        let start = f64::min(fast[i], may);
        took += 2.0 * length / (start.sqrt() + end.sqrt()).max(1.0);
    }
    Some(took)
}

/// The quickest way at this height: how long it takes, s, and how far it
/// goes until one has to go down, m. `None` where the way is too short for it.
fn at(ship: &Ship, air: &Air, trip: &Trip, high: f64) -> Option<(f64, f64)> {
    let steep = |rise: f64, degrees: f64| rise / degrees.to_radians().tan();
    let way = |first: f64, down: f64| {
        let first = steep((high - trip.from).abs(), first);
        let last = steep(high - trip.to, down);
        let level = trip.distance - first - last;
        if level < 0.0 {
            return None;
        }
        let legs = [
            (trip.from, high, first),
            (high, high, level),
            (high, trip.to, last),
        ]
        .map(|(from, to, along)| Leg { from, to, along });
        Some((time(ship, air, trip, &legs)?, first + level))
    };
    let firsts: &[f64] = if high > trip.from { &CLIMBS } else { &DESCENTS };
    (firsts.iter())
        .flat_map(|first| DESCENTS.map(|down| way(*first, down)))
        .flatten()
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The height that gets the ship there the soonest. Between heights as fast
/// it is the lowest, and the one it said `before` while that is as good.
/// `None` where the air slows nothing.
pub(crate) fn best(ship: &Ship, air: &Air, trip: &Trip, before: Option<f64>) -> Option<Height> {
    let highest = thin(ship, |h| air.at(h))?;
    let down = Height {
        high: trip.to,
        go: Go::Land,
    };
    let steepest = DESCENTS[DESCENTS.len() - 1].to_radians().tan();
    if trip.from - trip.to > trip.distance * steepest {
        return Some(down);
    }
    let lowest = trip.to.max(trip.floor);
    let worth = |time: f64| time * (1.0 + WORTH) + WORTH_S;
    let steps = (HEIGHTS - 1) as f64;
    let span = (highest - lowest).max(0.0);
    let tried: Vec<(f64, f64)> = (0..HEIGHTS)
        .map(|n| lowest + span * n as f64 / steps)
        .filter_map(|high| Some((high, at(ship, air, trip, high)?.0)))
        .collect();
    let here = (trip.from >= lowest)
        .then(|| at(ship, air, trip, trip.from))
        .flatten();
    let least = (tried.iter().map(|t| t.1).chain(here.map(|h| h.0))).min_by(f64::total_cmp)?;
    if let Some((time, until)) = here
        && time <= worth(least)
    {
        // As good as any: on until it is time to go down.
        if until < trip.speed * AHEAD {
            return Some(down);
        }
        let kept = before.filter(|b| (b - trip.from).abs() < trip.from * 0.1);
        return Some(Height {
            high: kept.unwrap_or_else(|| round(trip.from)),
            go: Go::Stay,
        });
    }
    let kept = before.filter(|b| *b >= lowest);
    let kept = kept.filter(|b| at(ship, air, trip, *b).is_some_and(|t| t.0 <= worth(least)));
    let high = kept.or_else(|| {
        let good = tried.iter().find(|t| t.1 <= worth(least))?;
        Some(round(good.0))
    })?;
    let go = match high - trip.from {
        off if off.abs() <= f64::max(high * 0.03, 500.0) => Go::Stay,
        off if off > 0.0 => Go::Up,
        _ => Go::Down,
    };
    Some(Height { high, go })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERMES: Ship = Ship {
        engines: 24.4,
        up: 19.6,
        ahead: 38.3,
        top: 1_200.0,
        combat: 250.0,
        drag: 0.000_731,
        left: [1.0, 0.767, 0.696, 0.652, 0.622, 0.6, 0.584, 0.572, 0.563],
        dense: 1.5,
    };

    /// About Pyro VI: 3 kg/m³ on the ground, none from 31 km on.
    fn thick(high: f64) -> f64 {
        3.0 * (-high / 14_000.0).exp() * (1.0 - high / 31_000.0).clamp(0.0, 1.0)
    }

    fn trip(from: f64, distance: f64, speed: f64) -> Trip {
        Trip {
            from,
            to: 0.0,
            distance,
            speed,
            floor: 300.0,
            radius: 1_500_000.0,
        }
    }

    fn best_of(t: Trip) -> Height {
        let air = Air::new(t.from, thick(t.from), Some(&thick));
        best(&HERMES, &air, &t, None).unwrap()
    }

    #[test]
    fn the_top_speed_in_air_is_the_recorded_one() {
        // Pyro VI, level: 116 m/s at 2.18 kg/m³, 168 at 1.06.
        assert!((level(&HERMES, 2.18) - 116.0).abs() < 1.0);
        assert!((level(&HERMES, 1.06) - 168.0).abs() < 5.0);
        assert_eq!(level(&HERMES, 0.0), 1_200.0);
    }

    #[test]
    fn without_a_target_it_is_where_the_air_gets_thin() {
        let high = thin(&HERMES, thick).unwrap();
        assert!((25_000.0..=31_000.0).contains(&high), "{high}");
        assert_eq!(high % 1_000.0, 0.0);
        assert_eq!(thin(&HERMES, |_| 0.01), None);
        let up = cruise(&HERMES, 5_000.0, thick(5_000.0), Some(&thick)).unwrap();
        assert_eq!(up, Height { high, go: Go::Up });
        assert_eq!(cruise(&HERMES, high, thick(high), Some(&thick)), None);
        assert_eq!(cruise(&HERMES, 5_000.0, 1.0, None), None);
    }

    #[test]
    fn the_further_it_is_the_higher() {
        let high = |km: f64| best_of(trip(500.0, km * 1000.0, 100.0)).high;
        let all = [5.0, 30.0, 100.0, 400.0].map(high);
        assert!(all.is_sorted(), "{all:?}");
        assert!(all[0] < 3_000.0 && all[3] > 24_000.0, "{all:?}");
    }

    #[test]
    fn it_says_up_then_stay_then_down() {
        let up = best_of(trip(500.0, 300_000.0, 100.0));
        assert_eq!(up.go, Go::Up);
        let stay = best_of(trip(up.high, 200_000.0, 900.0));
        assert_eq!(
            stay,
            Height {
                high: up.high,
                go: Go::Stay
            }
        );
        let down = best_of(trip(up.high, 45_000.0, 1_000.0));
        assert_eq!(
            down,
            Height {
                high: 0.0,
                go: Go::Land
            }
        );
    }

    #[test]
    fn it_stays_over_the_ground_and_says_nothing_without_air() {
        let mut t = trip(9_000.0, 40_000.0, 100.0);
        t.floor = 8_000.0;
        assert!(best_of(t).high >= 8_000.0);
        let none = Air::new(9_000.0, 0.0, Some(&|_| 0.0));
        assert_eq!(best(&HERMES, &none, &t, None), None);
    }

    #[test]
    fn it_does_not_change_its_mind_for_seconds() {
        let t = trip(500.0, 300_000.0, 100.0);
        let air = Air::new(t.from, thick(t.from), Some(&thick));
        let first = best(&HERMES, &air, &t, None).unwrap().high;
        let next = best(&HERMES, &air, &t, Some(first + 1_000.0)).unwrap().high;
        assert_eq!(next, first + 1_000.0);
    }
}
