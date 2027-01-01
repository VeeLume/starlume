//! The way down to the target, for who cannot see the ground: when to go
//! down, how steep, and how fast at most.
//!
//! The path ends [`GATE_HIGH`] over the target and [`GATE`] before it; from
//! there it goes in flat, to [`HOVER`] over the target. Hills on the way are
//! flown over: the path is a string pulled tight over them. Who is late goes
//! down steeper, straight down if need be: a detour is not worth it.

use serde::Serialize;

use crate::braking::{Air, Ship};

/// How steep one goes down when one is in time, degrees: what the travel
/// height counts with too.
const STEEP: f64 = 30.0;
/// The path goes in flat from so far before the target, m, and so high.
const GATE: f64 = 2_000.0;
const GATE_HIGH: f64 = 300.0;
/// One flies to a point of the path at least so far on, m.
const AIM: f64 = 500.0;
/// and no nearer to the target than this share of the way.
const NEXT: f64 = 0.2;
/// It ends so high over the target, m: the rest is straight down.
const HOVER: f64 = 50.0;
/// So high over the ground on the way, m,
const CLEAR: f64 = 150.0;
/// but not yet right in front of the ship, m.
const CLEAR_FROM: f64 = 1_500.0;
/// Nearer than this one is over the target, m.
const OVER_IT: f64 = 150.0;
/// Slower than this a ship hovers, m/s.
const HOVERS: f64 = 30.0;
/// To stop, a ship gets this share of the way.
const SAFE: f64 = 0.75;
/// Until the nose is down, s.
const REACTION: f64 = 2.0;
const FAR: f64 = 1e6;
/// The ground is looked at in so many points up to the last stretch, and in
/// so many on that.
const FIRST: usize = 80;
const LAST: usize = 16;
/// The picture has so many points, and is at least this share as wide as the
/// way goes down: a dive looks like one.
const POINTS: usize = 49;
const WIDE: f64 = 0.8;
/// Climbing faster than this away from the target one leaves, m/s.
const CLIMBS: f64 = 5.0;

/// Where on the way down one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// Not time to go down yet.
    Ahead,
    Down,
    /// The last stretch, flat.
    In,
}

/// The way down. Heights are m over the body's radius.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Approach {
    pub phase: Phase,
    /// Until it is time to go down, s.
    pub in_s: Option<f64>,
    /// How steep to fly, degrees down; `None` where the target
    /// is behind, or nearer than the position is sure.
    pub angle: Option<f64>,
    /// How steep the ship flies; `None` while it hovers.
    pub flown: Option<f64>,
    /// Faster than this it does not stop in time, m/s. `None`: it does.
    pub speed: Option<f64>,
    /// It flies faster than that.
    pub fast: bool,
    /// How high the ship is over the ground, m.
    pub over: f64,
    /// The picture, every so many m from the ship towards the target.
    pub step: f64,
    pub ground: Vec<f64>,
    /// Ends at the target.
    pub path: Vec<f64>,
    /// Empty while the ship does not fly there.
    pub ship: Vec<f64>,
}

/// Where the ship is and how it flies.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Flying {
    pub altitude: f64,
    pub radar: Option<f64>,
    /// Along the ground, and how fast up, m/s.
    pub level: f64,
    pub vsi: f64,
    /// How fast it comes nearer to the target, m/s.
    pub closing: f64,
    /// The target's height, and how far it is along the ground, m.
    pub to: f64,
    pub distance: f64,
    pub sure: f64,
}

/// A point of the way: how far from the ship, how high.
type P = (f64, f64);

/// The string from the first point to the last, pulled tight over the others.
fn tight(points: impl Iterator<Item = P>) -> Vec<P> {
    let mut out: Vec<P> = Vec::new();
    for p in points {
        while let [.., a, b] = out[..] {
            if (b.1 - a.1) * (p.0 - a.0) > (p.1 - a.1) * (b.0 - a.0) {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    out
}

/// How high a line of points is so far on.
fn on(line: &[P], far: f64) -> f64 {
    let n = line.partition_point(|p| p.0 <= far);
    match (n.checked_sub(1).map(|n| line[n]), line.get(n)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (far - a.0) / (b.0 - a.0).max(1e-9),
        (Some(a), None) => a.1,
        (None, b) => b.map_or(0.0, |b| b.1),
    }
}

/// Degrees down from one point to the other.
fn steep(a: P, b: P) -> f64 {
    (a.1 - b.1).atan2((b.0 - a.0).max(1.0)).to_degrees()
}

/// `ground` has its height so far on towards the target; `was` is what it
/// said last. `None`: the ship flies somewhere else.
pub(crate) fn approach(
    ship: &Ship,
    air: &Air,
    f: &Flying,
    was: Option<Phase>,
    ground: impl Fn(f64) -> f64,
) -> Option<Approach> {
    let d = f.distance;
    let hovers = f.level < HOVERS;
    let towards = hovers || f.closing > f.level * 0.3;
    let down = matches!(was, Some(Phase::Down | Phase::In));
    if !towards && !(down && f.vsi < CLIMBS) {
        return None;
    }
    // Where nobody knows the place that well the last stretch is longer.
    let gate = GATE.max(f.sure + 1_000.0);
    let near = (d - gate * 1.5).max(0.0);
    let reach = d.max((f.altitude - f.to) * WIDE).max(OVER_IT);
    let ground: Vec<P> = (0..FIRST)
        .map(|n| near * n as f64 / FIRST as f64)
        .take_while(|_| near > 0.0)
        .chain((0..=LAST).map(|n| near + (d - near) * n as f64 / LAST as f64))
        .chain((1..=LAST).map(|n| d + (reach - d) * n as f64 / LAST as f64))
        .map(|far| (far, ground(far)))
        .collect();
    let hills = (ground
        .iter()
        .filter(|g| (0.0..=gate * 1.5).contains(&(d - g.0))))
    .map(|g| g.1 + CLEAR)
    .fold(f.to + GATE_HIGH, f64::max);
    // The way bends down slowly: as the engines turn it.
    let engines = ship.pull(air.at(f.altitude), 0.0).max(1.0);
    let bend = f.level * REACTION + f.level * f.level / engines * (STEEP / 2.0).to_radians().tan();
    let drop = f.altitude - hills;
    let tan = STEEP.to_radians().tan();
    // The last stretch, and the point of it one flies to: the gate, and then
    // on along it, so that the way bends instead of breaking. Who is high over
    // it looks further on, or it would get steeper than it has to.
    let end = (d, f.to + HOVER);
    let at = |far: f64| (d - far, hills);
    let begins = at(gate.min(d));
    let last = tight(
        std::iter::once(begins)
            .chain(ground.iter().filter_map(|g| {
                let left = d - g.0;
                let clear = HOVER * (left / OVER_IT).min(1.0);
                (g.0 > begins.0 && left > 0.0).then_some((g.0, g.1 + clear))
            }))
            .chain([end]),
    );
    let ahead = (2.0 * bend).max(drop / tan).max(AIM);
    let aim = d - gate.min((d - ahead).max(d * NEXT));
    let aim = if d <= gate {
        // Flown into it lower than it is, one goes straight on from there.
        let straight = f.altitude + (end.1 - f.altitude) * aim / d.max(1.0);
        (aim, on(&last, aim).min(straight).max(end.1))
    } else {
        (aim, on(&last, aim))
    };
    let from = (0.0, f.altitude);
    let first = tight(
        std::iter::once(from)
            .chain(ground.iter().filter_map(|g| {
                let clear = CLEAR * (g.0 / CLEAR_FROM).min(1.0);
                (g.0 > 0.0 && g.0 < aim.0 && d > gate).then_some((g.0, g.1 + clear))
            }))
            .chain([aim]),
    );
    let path: Vec<P> = (first.iter().copied())
        .chain(last.iter().copied().filter(|p| p.0 > aim.0))
        .collect();

    let start = gate + drop.max(0.0) / tan + bend;
    if !towards && d > start * 1.5 {
        // It flies somewhere else.
        return None;
    }
    let phase = match was {
        _ if d <= gate => Phase::In,
        _ if drop < HOVER => Phase::Ahead,
        Some(Phase::Down) if d < start * 1.5 => Phase::Down,
        _ if d <= start => Phase::Down,
        _ => Phase::Ahead,
    };

    let flown = (f.level.hypot(f.vsi) >= HOVERS).then(|| (-f.vsi).atan2(f.level).to_degrees());
    let length: f64 = (path.windows(2))
        .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
        .sum();
    let speed = matches!(phase, Phase::Down | Phase::In).then(|| {
        let down = ((f.altitude - end.1) / length.max(1.0)).clamp(0.0, 1.0);
        let stops = |speed: f64| {
            let dense = |way: f64| {
                let far = d * (way / length.max(1.0)).min(1.0);
                air.at(on(&path, far))
            };
            let pull = |_: f64, dense: f64| ship.pull(dense, down);
            ship.stopping(speed, REACTION, FAR, dense, pull)
                .is_some_and(|way| way <= length * SAFE)
        };
        let (mut slow, mut fast) = (0.0, ship.top);
        if stops(fast) {
            return None;
        }
        for _ in 0..10 {
            let speed = (slow + fast) / 2.0;
            if stops(speed) {
                slow = speed;
            } else {
                fast = speed;
            }
        }
        Some(slow)
    });
    let speed = speed.flatten();
    let step = reach / (POINTS - 1) as f64;
    let drawn = |to: f64, high: &dyn Fn(f64) -> f64| {
        let points = (0..POINTS).map(|n| step * n as f64);
        points
            .take_while(|far| *far <= to + 1.0)
            .map(high)
            .collect()
    };
    Some(Approach {
        phase,
        in_s: (phase == Phase::Ahead && drop >= HOVER && f.closing > 5.0)
            .then_some((d - start) / f.closing),
        angle: match d {
            _ if !towards => None,
            d if d <= OVER_IT => Some(90.0),
            d => (d > f.sure).then(|| steep(first[0], first[1])),
        },
        flown,
        speed,
        fast: speed.is_some_and(|most| f.level.hypot(f.vsi) > most),
        over: f.radar.unwrap_or(f.altitude - ground[0].1).max(0.0),
        step,
        ground: drawn(reach, &|far| on(&ground, far)),
        path: drawn(d, &|far| on(&path, far)),
        ship: match flown {
            Some(_) if towards => drawn(reach, &|far| f.altitude + f.vsi / f.level.max(1.0) * far),
            _ => Vec::new(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIP: Ship = Ship {
        engines: 20.0,
        up: 20.0,
        ahead: 20.0,
        top: 1_000.0,
        combat: 250.0,
        drag: 0.0,
        left: [1.0; 9],
        dense: 1.0,
    };

    /// Towards a target 100 m high, so far away, going down by so many
    /// degrees.
    fn flying(altitude: f64, distance: f64, level: f64, down: f64) -> Flying {
        Flying {
            altitude,
            radar: None,
            level,
            vsi: -level * down.to_radians().tan(),
            closing: level,
            to: 100.0,
            distance,
            sure: 30.0,
        }
    }
    fn say(f: Flying, was: Option<Phase>, ground: impl Fn(f64) -> f64) -> Option<Approach> {
        approach(&SHIP, &Air::new(f.altitude, 0.0, None), &f, was, ground)
    }
    fn flat(_: f64) -> f64 {
        100.0
    }

    #[test]
    fn it_counts_down_to_the_way_down() {
        // 9,600 m down at 30 degrees: 16.6 km, 2 before the target, and it
        // takes 600 + 1,206 m until the ship goes down.
        let said = say(flying(10_000.0, 40_000.0, 300.0, 0.0), None, flat).unwrap();
        assert_eq!(said.phase, Phase::Ahead);
        let start: f64 = 2_000.0 + 9_600.0 / 30_f64.to_radians().tan() + 600.0 + 1_205.8;
        assert!((said.in_s.unwrap() - (40_000.0 - start) / 300.0).abs() < 0.1);
        let said = say(flying(10_000.0, start - 10.0, 300.0, 0.0), None, flat).unwrap();
        assert_eq!((said.phase, said.in_s), (Phase::Down, None));
        assert!((25.0..30.0).contains(&said.angle.unwrap()));
        assert_eq!(said.flown, Some(0.0));
    }

    #[test]
    fn the_path_goes_in_flat() {
        let said = say(
            flying(10_000.0, 18_600.0, 300.0, 30.0),
            Some(Phase::Down),
            flat,
        )
        .unwrap();
        let high = |left: f64| said.path[POINTS - 1 - (left / said.step).round() as usize];
        assert!((said.angle.unwrap() - 30.0).abs() < 0.5);
        assert!((said.path[0] - 10_000.0).abs() < 1.0);
        assert!((high(1_937.5) - 392.0).abs() < 5.0, "{}", high(1_937.5));
        assert!((high(0.0) - 150.0).abs() < 1.0);
        // In it, 300 m up 2 km before: 7 degrees.
        let said = say(flying(400.0, 1_990.0, 100.0, 5.0), Some(Phase::Down), flat).unwrap();
        assert_eq!(said.phase, Phase::In);
        assert!((said.angle.unwrap() - 7.1).abs() < 0.5, "{said:?}");
        // As good as standing 250 m before it: still a slant to it.
        let said = say(flying(350.0, 250.0, 1.0, 0.0), Some(Phase::In), flat).unwrap();
        assert!((30.0..=45.0).contains(&said.angle.unwrap()), "{said:?}");
        // Over the target there is only the way down.
        let said = say(flying(200.0, 40.0, 5.0, 0.0), Some(Phase::In), flat).unwrap();
        assert_eq!((said.phase, said.angle), (Phase::In, Some(90.0)));
        assert!((said.over - 100.0).abs() < 1.0);
    }

    #[test]
    fn it_leads_over_a_hill() {
        let hill = |far: f64| {
            if (9_000.0..11_000.0).contains(&far) {
                6_000.0
            } else {
                100.0
            }
        };
        let said = say(
            flying(10_000.0, 18_600.0, 300.0, 30.0),
            Some(Phase::Down),
            hill,
        )
        .unwrap();
        // Flatter first, then steeper.
        assert!((15.0..24.0).contains(&said.angle.unwrap()), "{said:?}");
        for (n, high) in said.path.iter().enumerate() {
            assert!(*high > hill(said.step * n as f64), "{n}: {high}");
        }
        // A hill right before the target lifts the last stretch.
        let near = |far: f64| if far < 17_500.0 { 700.0 } else { 100.0 };
        let said = say(
            flying(10_000.0, 18_600.0, 300.0, 30.0),
            Some(Phase::Down),
            near,
        )
        .unwrap();
        let before = POINTS - 1 - (2_000.0 / said.step) as usize;
        assert!(said.path[before] > 840.0, "{}", said.path[before]);
    }

    #[test]
    fn who_is_late_goes_down_steeper() {
        // 20 km up and only 10 before the target: no way round, just steep.
        let late = flying(20_000.0, 10_000.0, 300.0, 40.0);
        let said = say(late, Some(Phase::Down), flat).unwrap();
        assert_eq!(said.phase, Phase::Down);
        assert!((65.0..72.0).contains(&said.angle.unwrap()), "{said:?}");
        // The picture is wide enough for a dive to look like one.
        assert!((said.step * 48.0 - 15_920.0).abs() < 1.0);
        assert!(said.path.len() < said.ground.len());
        // Right over it: straight down, no faster than it can stop.
        let over = Flying {
            level: 1.0,
            vsi: -200.0,
            ..flying(3_000.0, 100.0, 0.0, 0.0)
        };
        let said = say(over, Some(Phase::In), flat).unwrap();
        assert_eq!((said.phase, said.angle), (Phase::In, Some(90.0)));
        assert!(said.flown.unwrap() > 89.0);
        assert!((230.0..320.0).contains(&said.speed.unwrap()), "{said:?}");
        assert!(!said.fast);
    }

    #[test]
    fn past_the_target_it_still_shows_the_ground() {
        let away = Flying {
            closing: -90.0,
            ..flying(1_600.0, 1_500.0, 90.0, 70.0)
        };
        let said = say(away, Some(Phase::In), flat).unwrap();
        assert_eq!((said.phase, said.angle), (Phase::In, None));
        assert!(said.ship.is_empty() && said.ground.len() == POINTS);
        // It climbs away, is far off, or never went there.
        let climbs = Flying { vsi: 20.0, ..away };
        assert_eq!(say(climbs, Some(Phase::In), flat), None);
        let gone = Flying {
            distance: 30_000.0,
            ..away
        };
        assert_eq!(say(gone, Some(Phase::Down), flat), None);
        assert_eq!(say(away, None, flat), None);
    }

    #[test]
    fn who_does_as_told_arrives() {
        let hills = |far: f64, d: f64| {
            let left = d - far;
            100.0 + 60.0 * (1.0 - (left / 900.0).cos()) * (left / 8_000.0).min(4.0)
        };
        for from in [6_000.0, 12_000.0, 30_000.0] {
            let (mut altitude, mut d, mut speed) = (from, from * 2.5 + 8_000.0, 400.0);
            let (mut was, mut down) = (None, 0.0_f64);
            let mut steepest = 0.0_f64;
            for _ in 0..4_000 {
                let at = flying(altitude, d, speed * down.to_radians().cos(), down);
                let said = say(at, was, |far| hills(far, d)).unwrap();
                was = Some(said.phase);
                assert!(altitude > hills(0.0, d) + 30.0, "{d}: {altitude}");
                let angle = said.angle.unwrap();
                if angle == 90.0 {
                    break;
                }
                if said.phase != Phase::Ahead {
                    // The nose comes down 2 degrees a second.
                    down += (angle - down).clamp(-1.0, 1.0);
                    steepest = steepest.max(down);
                }
                let most = said.speed.unwrap_or(400.0).min(400.0);
                speed = f64::max(most, speed - 10.0).max(HOVERS + 5.0);
                altitude -= speed * down.to_radians().sin() * 0.5;
                d -= speed * down.to_radians().cos() * 0.5;
            }
            assert!(d <= OVER_IT, "{d}");
            assert!((120.0..260.0).contains(&altitude), "{altitude}");
            assert!(steepest < 38.0, "{steepest}");
        }
    }

    #[test]
    fn no_faster_than_one_can_stop() {
        let said = say(flying(400.0, 1_990.0, 100.0, 5.0), None, flat).unwrap();
        // 2 s and v² / 40 (a little less for going down) in 1.5 km.
        let v = said.speed.unwrap();
        assert!((200.0..215.0).contains(&v), "{v}");
        assert!(!said.fast);
        let nearer = say(flying(200.0, 500.0, 100.0, 5.0), None, flat).unwrap();
        assert!(nearer.speed.unwrap() < 100.0 && nearer.fast);
    }
}
