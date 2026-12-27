//! Where the player's ship is on a planet or moon, and the way to a target.
//!
//! The game tells no position. What its telemetry does tell:
//!
//! - which place's area one is in ([`Tracker::entered`]), and the game files
//!   say where that place is on its body;
//! - where a quantum jump goes, and when it is over ([`Tracker::bound_for`]):
//!   it ends facing the place, a known way out;
//! - speed, heading and height near a body ([`Tracker::frame`]): from a
//!   known point on, the way since then gives the position (`sc-nav-geo`'s
//!   navigator).
//!
//! And the player can say it, on the map ([`Tracker::here`]).
//!
//! Every position comes with how far off it may be ([`Here::sure`]): it grows
//! on the way and shrinks at the next known point. Strafing is not in the
//! telemetry, so it is not in the position either.
//!
//! No I/O, no clock, no Tauri: the shell feeds it and keeps it. Points are
//! metres from the body's middle in the body's own frame, as `svc-maps` and
//! the page have them.

use sc_nav_geo::{Body, Geo, Navigator, Sample, V3, angle_diff};
use serde::{Deserialize, Serialize};
use svc_telemetry::{Frame, QuantumState};

/// About how far around an outpost its area reaches, m.
const AREA: f64 = 3_000.0;
/// Who comes in over its edge is known this much better, m.
const EDGE: f64 = 2_000.0;
/// Quantum travel to a place ends this much further out than the game files
/// say, m: measured by the ground heights after two jumps to Sunset Mesa
/// (5.0), 23.7 to 24.8 km out where the files say 20.
const FURTHER: f64 = 4_000.0;
/// How far off the end of a jump is known, m.
const ARRIVED: f64 = 1_500.0;
/// How far off a metre of flight makes the position, m.
const DRIFT: f64 = 0.03;
/// A pause in the telemetry is flown through straight on for so long, s.
const PAUSE: f64 = 15.0;
/// The navigator takes two frames for one flight up to this far apart, s.
const STEP: f64 = 1.5;
/// A point of the track for every so many metres, or for a turn.
const TRACK_EVERY: f64 = 250.0;
/// More points than this and every second one goes.
const TRACK_MOST: usize = 4_000;

/// A planet or moon.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    /// Its star map entry.
    pub id: String,
    /// m.
    pub radius: f64,
}

/// A place whose position is known.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// Its star map entry.
    pub id: String,
    pub ground: Ground,
    pub at: V3,
    /// Quantum travel to it ends so far from it, m.
    pub arrival: Option<f64>,
}

/// Where the ship is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Here {
    /// The body's star map entry.
    pub body: String,
    /// m from its middle.
    pub at: [f64; 3],
    /// How far off that may be, m.
    pub sure: f64,
    /// Where the nose points, degrees.
    pub heading: Option<f64>,
    /// m/s over the ground.
    pub speed: f64,
    pub landed: bool,
}

/// The way to the target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Way {
    /// Along the ground, m.
    pub distance: f64,
    /// Degrees, 0 is north.
    pub bearing: f64,
    /// Degrees to turn, to the right where positive.
    pub turn: Option<f64>,
    /// At this speed, s. `None` when one does not come closer.
    pub arrival: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub body: String,
    pub at: [f64; 3],
    /// Its place's star map entry; `None` for a spot of bare ground.
    pub place: Option<String>,
}

/// What a point known for certain said about the way there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Miss {
    /// How far the position was off, m.
    pub off: f64,
    /// How far it said it might be.
    pub sure: f64,
    /// Flown since the last known point, m.
    pub flown: f64,
}

/// A way flown over the ground of one body, over by now.
#[derive(Debug, Clone, PartialEq)]
pub struct Flown {
    pub body: String,
    /// Unix milliseconds.
    pub since: i64,
    pub until: i64,
    pub points: Vec<V3>,
}

#[derive(Default)]
pub struct Tracker {
    nav: Navigator,
    ground: Option<Ground>,
    sure: f64,
    flown: f64,
    /// The place whose area one is in.
    inside: Option<Spot>,
    /// The place quantum travel goes to, and how much of it is left, m.
    bound: Option<Spot>,
    left: Option<f64>,
    last: Option<Sample>,
    target: Option<Target>,
    track: Vec<V3>,
    /// When it began, s.
    since: f64,
    /// The ones before it, until they are taken.
    done: Vec<Flown>,
    /// Another track, not the last one gone on.
    track_id: u32,
    miss: Option<Miss>,
}

impl Tracker {
    /// The player is in this place's area now; `None` for somewhere
    /// without a position on a body.
    pub fn entered(&mut self, spot: Option<Spot>) {
        self.inside = spot;
        let Some(spot) = self.inside.clone() else {
            return;
        };
        let known = (self.position()).filter(|_| self.ground.as_ref() == Some(&spot.ground));
        if let Some(at) = known
            && self.sure <= AREA
            && over_ground(&at, &spot) <= AREA * 1.5 + self.sure
        {
            return;
        }
        // One came over the edge of it, so the middle lies ahead.
        let mut at = Geo::from_fixed(spot.at);
        let from = (self.last)
            .filter(|s| s.speed > 20.0 && s.altitude.is_some())
            .map(|s| s.heading + 180.0);
        let mut sure = AREA;
        if let Some(from) = from {
            at = at.step(from, AREA * 0.9 / spot.ground.radius);
            sure = EDGE;
            at.r = spot.ground.radius + self.last.and_then(|s| s.altitude).unwrap_or(0.0);
        }
        self.fix(&spot.ground, at.to_fixed(), sure);
    }

    /// One telemetry frame, received at `ms` (Unix milliseconds).
    pub fn frame(&mut self, ms: i64, frame: &Frame) {
        let Some(vehicle) = &frame.vehicle else {
            return;
        };
        if (vehicle.quantum.as_ref()).is_some_and(|q| q.state == QuantumState::Traveling) {
            self.lose();
            self.left = (vehicle.quantum.as_ref())
                .and_then(|q| q.remaining_m)
                .or(self.left);
            return;
        }
        let Some(flight) = &vehicle.flight else {
            return;
        };
        let i = &flight.instruments;
        self.sample(Sample {
            t: ms as f64 / 1000.0,
            speed: f64::from(i.speed),
            heading: (i.heading.map(f64::from))
                .or(self.last.map(|s| s.heading))
                .unwrap_or(0.0),
            vsi: f64::from(i.vertical_speed),
            altitude: i.altitude.map(f64::from),
            radar: i.radar_altitude.map(f64::from),
            landed: flight.landed,
            g: i.g_meter.map_or(0.0, |g| f64::from(g.current)),
        });
        if self.left.take().is_some_and(|m| m < 500.0) {
            self.arrive();
        }
    }

    /// Quantum travel goes to this place.
    pub fn bound_for(&mut self, spot: Option<Spot>) {
        self.bound = spot;
    }

    /// Quantum travel has ended where it should: facing the place, its
    /// arrival distance away.
    fn arrive(&mut self) {
        let (Some(spot), Some(s)) = (self.bound.take(), self.last) else {
            return;
        };
        let (Some(arrival), Some(altitude)) = (spot.arrival, s.altitude) else {
            return;
        };
        let place = Geo::from_fixed(spot.at);
        let high = spot.ground.radius + altitude;
        let arrival = arrival + FURTHER;
        let cos = (place.r.powi(2) + high.powi(2) - arrival.powi(2)) / (2.0 * place.r * high);
        let far = cos.clamp(-1.0, 1.0).acos();
        // The way back starts at the place, the heading is the one here.
        let mut back = s.heading + 180.0;
        let mut at = place;
        for _ in 0..4 {
            at = place.step(back, far);
            back += angle_diff(s.heading, at.bearing_to(&place));
        }
        at.r = high;
        self.fix(&spot.ground, at.to_fixed(), ARRIVED);
    }

    fn sample(&mut self, s: Sample) {
        let before = self.last.replace(s);
        if let Some(before) = before {
            let gap = s.t - before.t;
            if gap <= 0.0 {
                return;
            }
            if gap >= PAUSE && before.speed > 20.0 {
                self.lose();
            }
            // Higher or lower than it can have flown: it was put there.
            if let (Some(was), Some(is)) = (before.altitude, s.altitude)
                && (is - was).abs() > before.speed.max(s.speed) * gap * 1.5 + 300.0
            {
                self.lose();
            }
            if s.altitude.is_some() && gap > STEP && gap < PAUSE {
                // The game hung, or was loading: it flew on all the same.
                let steps = (gap / STEP).ceil();
                for n in 1..steps as usize {
                    self.nav.on_sample(partway(&before, &s, n as f64 / steps));
                }
                self.sure += before.speed.max(s.speed) * gap * 0.3;
            }
            let way = (before.speed + s.speed) / 2.0 * gap.min(PAUSE);
            self.flown += way;
            self.sure += way * DRIFT;
        }
        self.nav.on_sample(s);
        if self.nav.stale() {
            return self.lose();
        }
        self.leave_track(before.is_some_and(|b| b.landed) != s.landed);
    }

    /// The player says so.
    pub fn here(&mut self, ground: &Ground, at: V3) {
        self.fix(ground, at, 30.0);
    }

    fn fix(&mut self, ground: &Ground, at: V3, sure: f64) {
        let known = self.position().filter(|_| {
            self.ground.as_ref() == Some(ground) && self.sure < f64::INFINITY && self.flown > 0.0
        });
        // Only what is known better tells.
        self.miss = known.filter(|_| sure < self.sure).map(|p| Miss {
            off: Geo::from_fixed(p).angle_to(&Geo::from_fixed(at)) * ground.radius,
            sure: self.sure,
            flown: self.flown,
        });
        if known.is_none() {
            self.end_track();
            self.since = self.last.map_or(0.0, |s| s.t);
        }
        let body = Body {
            id: ground.id.clone(),
            name: String::new(),
            center: [0.0; 3],
            radius_m: ground.radius,
            period_h: 0.0,
            atmo_km: None,
            phase_deg: Some(0.0),
        };
        self.nav
            .on_body_fix(&body, self.last.map_or(0.0, |s| s.t), at);
        self.ground = Some(ground.clone());
        self.sure = sure;
        self.flown = 0.0;
        self.aim();
        self.leave_track(true);
    }

    /// Where one is, is not known any more: a quantum jump, or out in space.
    pub fn lose(&mut self) {
        if self.ground.is_none() {
            return;
        }
        self.end_track();
        self.nav = Navigator::default();
        self.ground = None;
    }

    fn end_track(&mut self) {
        let points = std::mem::take(&mut self.track);
        self.track_id += 1;
        // One that never left its place is none.
        if points.len() < 3 {
            return;
        }
        let ms = |t: f64| (t * 1000.0) as i64;
        self.done.push(Flown {
            body: self.ground.as_ref().map_or(String::new(), |g| g.id.clone()),
            since: ms(self.since),
            until: ms(self.last.map_or(self.since, |s| s.t)),
            points,
        });
    }

    /// The ways that ended since the last time this was asked.
    pub fn take_flown(&mut self) -> Vec<Flown> {
        std::mem::take(&mut self.done)
    }

    pub fn fly_to(&mut self, target: Option<Target>) {
        self.target = target;
        self.aim();
    }

    /// The navigator's target, while that is on the body one is at.
    fn aim(&mut self) {
        let on = self.ground.as_ref().map(|g| g.id.as_str());
        let to = (self.target.as_ref()).filter(|t| Some(t.body.as_str()) == on);
        self.nav.set_target(to.map(|t| Geo::from_fixed(t.at)));
    }

    fn position(&self) -> Option<V3> {
        self.ground.as_ref()?;
        self.nav.position().map(|p| p.to_fixed())
    }

    fn leave_track(&mut self, always: bool) {
        let Some(at) = self.position() else { return };
        let far = self.track.last().map_or(f64::INFINITY, |p| gap(*p, at));
        if far < if always { 1.0 } else { TRACK_EVERY } {
            return;
        }
        if self.track.len() >= TRACK_MOST {
            let mut n = 0;
            self.track.retain(|_| {
                n += 1;
                n % 2 == 1
            });
            self.track_id += 1;
        }
        self.track.push(at);
    }

    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    /// The last known point's verdict on the way to it.
    pub fn miss(&self) -> Option<Miss> {
        self.miss
    }

    pub fn state(&self) -> Option<Here> {
        let s = self.last;
        Some(Here {
            body: self.ground.as_ref()?.id.clone(),
            at: self.position()?,
            sure: self.sure,
            heading: s.filter(|s| s.altitude.is_some()).map(|s| s.heading),
            speed: s.map_or(0.0, |s| s.speed),
            landed: s.is_some_and(|s| s.landed),
        })
    }

    pub fn way(&self) -> Option<Way> {
        let ground = self.ground.as_ref()?;
        let to = self.target.as_ref().filter(|t| t.body == ground.id)?;
        let (from, to) = (self.nav.position()?, Geo::from_fixed(to.at));
        let distance = from.angle_to(&to) * ground.radius;
        let bearing = from.bearing_to(&to);
        let flying = self.last.filter(|s| s.altitude.is_some());
        let closing = flying.map_or(0.0, |s| {
            let level = (s.speed * s.speed - s.vsi * s.vsi).max(0.0).sqrt();
            let along = self.nav.track().unwrap_or(s.heading);
            level * sc_nav_geo::angle_diff(bearing, along).to_radians().cos()
        });
        Some(Way {
            distance,
            bearing,
            turn: flying.map(|s| sc_nav_geo::angle_diff(bearing, s.heading)),
            arrival: (closing > 5.0).then(|| distance / closing),
        })
    }

    /// The way flown since the position is known: which track it is, and its
    /// points from the one numbered `from` on (all of another track).
    pub fn track(&self, id: u32, from: usize) -> (u32, &[V3]) {
        let from = if id == self.track_id { from } else { 0 };
        (self.track_id, &self.track[from.min(self.track.len())..])
    }
}

fn gap(a: V3, b: V3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn over_ground(at: &V3, spot: &Spot) -> f64 {
    Geo::from_fixed(*at).angle_to(&Geo::from_fixed(spot.at)) * spot.ground.radius
}

fn partway(a: &Sample, b: &Sample, u: f64) -> Sample {
    let mix = |x: f64, y: f64| x + (y - x) * u;
    Sample {
        t: mix(a.t, b.t),
        speed: mix(a.speed, b.speed),
        heading: a.heading + sc_nav_geo::angle_diff(b.heading, a.heading) * u,
        vsi: mix(a.vsi, b.vsi),
        altitude: (a.altitude.zip(b.altitude)).map(|(x, y)| mix(x, y)),
        ..*b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 300_000.0;

    fn ground() -> Ground {
        Ground {
            id: "moon".into(),
            radius: R,
        }
    }
    /// A place on the equator so many metres east of the first one.
    fn spot(id: &str, east: f64) -> Spot {
        let lon = east / R;
        let r = R + 400.0;
        Spot {
            id: id.into(),
            ground: ground(),
            at: [r * lon.cos(), r * lon.sin(), 0.0],
            arrival: Some(25_000.0),
        }
    }
    fn flying(t: f64, speed: f64, heading: f64) -> Sample {
        Sample {
            t,
            speed,
            heading,
            vsi: 0.0,
            // Low: over the ground it is as far as through the air.
            altitude: Some(100.0),
            radar: Some(60.0),
            landed: false,
            g: 1.0,
        }
    }
    fn landed(t: f64) -> Sample {
        Sample {
            speed: 0.0,
            altitude: Some(403.0),
            radar: Some(3.0),
            landed: true,
            ..flying(t, 0.0, 90.0)
        }
    }
    /// From the first place 20 km to the east at 200 m/s, ten frames a second.
    fn flown() -> Tracker {
        let mut t = Tracker::default();
        t.entered(Some(spot("a", 0.0)));
        t.sample(landed(0.0));
        t.here(&ground(), spot("a", 0.0).at);
        t.entered(None);
        // The navigator starts from a standing ship.
        (1..=1000).for_each(|n| t.sample(flying(f64::from(n) * 0.1, 200.0, 90.0)));
        t
    }

    #[test]
    fn a_ship_at_a_place_is_somewhere_in_its_area() {
        let mut t = Tracker::default();
        assert_eq!(t.state(), None);
        t.entered(Some(spot("a", 0.0)));
        t.sample(landed(0.0));
        let here = t.state().unwrap();
        assert_eq!((here.sure, here.landed), (AREA, true));
        assert!(gap(here.at, spot("a", 0.0).at) < 5.0);
    }

    #[test]
    fn it_goes_where_the_ship_flies() {
        let t = flown();
        let here = t.state().unwrap();
        let off = over_ground(&here.at, &spot("b", 20_000.0));
        assert!(off < 40.0, "{off}");
        assert!(here.sure > 530.0 && here.sure < 730.0);
        let (id, track) = t.track(0, 0);
        assert!(track.len() > 60 && track.len() < 90, "{}", track.len());
        assert_eq!(t.track(id, track.len()).1.len(), 0);
        assert_eq!(t.track(id + 1, 5).1.len(), track.len());
    }

    #[test]
    fn at_the_next_place_it_goes_on_by_itself() {
        let mut t = flown();
        let before = t.state().unwrap();
        t.entered(Some(spot("b", 20_500.0)));
        assert_eq!(t.state().unwrap(), before);
        assert_eq!(t.miss(), None);
    }

    fn jumping(ms: i64, left: Option<f64>, altitude: f32) -> (i64, Frame) {
        let state = if left.is_some() { "Traveling" } else { "Idle" };
        let mut frame: serde_json::Value =
            serde_json::from_str(include_str!("../tests/frame.json")).unwrap();
        frame["vehicle"]["quantum"]["state"] = state.into();
        frame["vehicle"]["quantum"]["remaining_m"] = left.into();
        frame["vehicle"]["flight"]["instruments"]["altitude"] = altitude.into();
        frame["vehicle"]["flight"]["instruments"]["heading"] = 90.0.into();
        (ms, serde_json::from_value(frame).unwrap())
    }

    #[test]
    fn a_jump_to_a_place_ends_facing_it() {
        let play = |last: f64| {
            let mut t = Tracker::default();
            t.bound_for(Some(spot("b", 50_000.0)));
            for (ms, frame) in [
                jumping(0, Some(90_000.0), 12_000.0),
                jumping(50, Some(last), 10_401.0),
                jumping(100, None, 10_400.0),
            ] {
                t.frame(ms, &frame);
            }
            t.state()
        };
        let here = play(2.0).unwrap();
        let place = spot("b", 50_000.0).at;
        // On the equator, west of it and 10 km up.
        assert!((gap(here.at, [0.0; 3]) - R - 10_400.0).abs() < 1.0);
        let far = over_ground(&here.at, &spot("b", 50_000.0));
        assert!((far - 26_600.0).abs() < 400.0, "{far}");
        assert!(here.at[1] < place[1] && here.at[2].abs() < 1.0);
        assert_eq!(here.sure, ARRIVED);
        // One broken off ends anywhere.
        assert_eq!(play(40_000.0), None);
    }

    #[test]
    fn somewhere_else_altogether_it_starts_over() {
        let mut t = flown();
        t.entered(Some(spot("far", 200_000.0)));
        let here = t.state().unwrap();
        // It came from the west, over the edge.
        let off = over_ground(&here.at, &spot("far", 200_000.0));
        assert!((off - AREA * 0.9).abs() < 1.0);
        assert!(over_ground(&here.at, &spot("far", 197_000.0)) < AREA * 0.9);
    }

    #[test]
    fn high_above_or_after_a_jump_it_is_lost() {
        let mut t = flown();
        t.sample(Sample {
            altitude: None,
            ..flying(100.1, 200.0, 90.0)
        });
        assert_eq!(t.state(), None);
        assert_eq!(t.way(), None);
        // What was flown until then is told once.
        let flown = t.take_flown();
        assert_eq!((flown.len(), flown[0].body.as_str()), (1, "moon"));
        assert!(flown[0].points.len() > 60);
        assert_eq!((flown[0].since, flown[0].until), (0, 100_100));
        assert!(t.take_flown().is_empty());
        assert!(t.track(0, 0).1.is_empty());
    }

    #[test]
    fn a_ship_put_elsewhere_is_lost() {
        let mut t = flown();
        t.sample(Sample {
            altitude: Some(700.0),
            ..flying(100.1, 200.0, 90.0)
        });
        assert_eq!(t.state(), None);
    }

    #[test]
    fn it_flies_on_through_a_pause() {
        let mut t = flown();
        let sure = t.state().unwrap().sure;
        t.sample(flying(105.0, 200.0, 90.0));
        let here = t.state().unwrap();
        assert!(over_ground(&here.at, &spot("b", 21_000.0)) < 60.0);
        assert!(here.sure > sure + 250.0);
    }

    #[test]
    fn the_way_to_a_target() {
        let mut t = flown();
        let to = Target {
            body: "moon".into(),
            at: spot("b", 40_000.0).at,
            place: Some("b".into()),
        };
        t.fly_to(Some(to.clone()));
        let way = t.way().unwrap();
        assert!((way.distance - 20_000.0).abs() < 50.0);
        assert!(way.turn.unwrap().abs() < 0.1);
        assert!((way.arrival.unwrap() - 100.0).abs() < 1.0);
        // Behind it: a half turn, and no arrival.
        t.fly_to(Some(Target {
            at: spot("a", 0.0).at,
            ..to.clone()
        }));
        let way = t.way().unwrap();
        assert!(way.turn.unwrap().abs() > 179.0);
        assert_eq!(way.arrival, None);
        // On another body there is no way over the ground.
        t.fly_to(Some(Target {
            body: "other".into(),
            ..to
        }));
        assert_eq!(t.way(), None);
    }

    #[test]
    fn the_player_knows_best() {
        let mut t = flown();
        t.here(&ground(), spot("b", 20_300.0).at);
        assert!((t.miss().unwrap().off - 300.0).abs() < 40.0);
        assert_eq!(t.state().unwrap().sure, 30.0);
    }
}
