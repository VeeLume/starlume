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
//! And the player can say it, on the map ([`Tracker::here`]), or the game
//! itself does, on its `r_DisplayInfo` overlay ([`Tracker::seen`]).
//!
//! Every position comes with how far off it may be ([`Here::sure`]): it grows
//! on the way and shrinks at the next known point. Strafing is not in the
//! telemetry, so it is in the position only while the display tells it.
//!
//! No I/O, no clock, no Tauri: the shell feeds it and keeps it. Points are
//! metres from the body's middle in the body's own frame, as `svc-maps` and
//! the page have them.

use std::collections::VecDeque;

use sc_nav_geo::{Body, Cue, Geo, Navigator, Sample, V3, angle_diff};
use serde::{Deserialize, Serialize};
use svc_telemetry::{Frame, QuantumState};

use braking::Air;

mod approach;
mod braking;
mod drives;
mod numbers;
mod pull_up;
mod routes;
mod space;
mod stops;
mod travel;

pub use approach::{Approach, Phase};
pub use braking::{ByHeight, Ship};
pub use drives::{CourseTrip, Drive, Drives, Seen};
pub use numbers::{Known, Numbers, Shard, is_number};
pub use pull_up::{Call, PullUp};
pub use routes::Routes;
pub use space::{InSpace, Jump, Place, Places, Space};
pub use stops::{Load, Stops, Thrust};
pub use travel::{Go, Height, cruise};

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
/// How far off what the game's own display says may be, m: it is the
/// camera's position, and it is read a moment later.
const SEEN: f64 = 30.0;
/// It must be as high as the telemetry says the ship is, give or take this,
/// m, and a second's climb.
const SEEN_HIGH: f64 = 150.0;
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
/// m/s² per G.
const G: f64 = 9.806_65;
/// What the ship does is measured over so long, s.
const FELT: f64 = 1.0;
/// It flies steadily while its speed, climb and nose change less than this,
/// m/s² and degrees a second.
const STEADY: f64 = 0.4;
const STEADY_NOSE: f64 = 0.5;
/// From the word to brake until the ship does, s.
const REACTION: f64 = 2.0;
/// No ship needs further to stop, m.
const FAR: f64 = 1e6;
/// One is over the target this near it, m, or nearer than one is high.
const OVER: f64 = 1_000.0;
/// Sinking slower than this is no fall, m/s,
const SINKING: f64 = 5.0;
/// and slower than this one no longer has to brake.
const SLOW: f64 = 15.0;
/// The height to travel at is worked out so often, s,
const TRAVEL_EVERY: f64 = 1.0;
/// this far over the ground on the way, m, looked at so often, m, but for
/// this much at both ends, where one climbs and lands.
const OVER_GROUND: f64 = 300.0;
const GROUND_EVERY: f64 = 500.0;
const GROUND_ENDS: f64 = 2_000.0;
/// at no more points than this. Nearer than this the height is no matter, m.
const GROUND_MOST: f64 = 400.0;
const TRAVEL_LEAST: f64 = 5_000.0;
/// One looks so far ahead over the ground, s,
const LOOK: f64 = 45.0;
/// but at least and at most so far, m,
const LOOK_LEAST: f64 = 4_000.0;
const LOOK_MOST: f64 = 40_000.0;
/// at so many points.
const LOOK_POINTS: usize = 49;
/// Slower than this one is landing, and the ground is meant to come, m/s.
const LANDING: f64 = 60.0;
/// Closer over the ground than this counts as into it, m.
const CLEAR: f64 = 30.0;
/// Slower than [`LANDING`], ground this soon ahead counts, s, and nearer to
/// the way than this, m: but only where the position is known this well, m,
/// and not this near the target, m, where one lands.
const LOW_SOON: f64 = 12.0;
const LOW_CLEAR: f64 = 10.0;
const LOW_SURE: f64 = 100.0;
const LOW_LANDS: f64 = 1_000.0;
/// Up to this height the game measures the ground below the ship, m, and the
/// map's is no further off than this, m.
const MEASURED: f64 = 450.0;
const MAP_OFF: f64 = 60.0;
/// The ground's slope is taken over so far, m.
const SLOPE: f64 = 60.0;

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

/// Where the ship flies into the ground if nobody does anything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    pub at: V3,
    /// From here to there, m.
    pub way: f64,
    /// m/s,
    pub speed: f64,
    /// and how much of it goes into the ground there.
    pub hard: f64,
    /// How much of the way goes down: 1 straight down, below 0 up.
    pub down: f64,
    /// Now: the height over the radius, m, and the air, kg/m³.
    pub altitude: f64,
    pub air: f64,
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

/// What to do about the speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Brake {
    /// Not yet.
    Later,
    /// In less than ten seconds.
    Soon,
    /// Now, or it flies past.
    Now,
    /// The ship stands at the target.
    There,
    /// One does not come closer: nothing to brake for.
    Away,
}

/// How to come to a stop at the target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Stop {
    pub brake: Brake,
    /// s until then, 0 from then on; `None` when one does not come closer.
    pub in_s: Option<f64>,
    /// Stopping from this speed takes so far, m.
    pub way: f64,
}

/// The ground along the way the ship flies. Heights are m over the body's
/// radius.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Ahead {
    /// From one point to the next, m. The first is below the ship.
    pub step: f64,
    pub ground: Vec<f64>,
    /// The highest the ship may meet there: it may be that far off.
    pub peaks: Vec<f64>,
    /// Where the ship is, and would be at each point.
    pub ship: Vec<f64>,
    /// So far ahead it flies into the ground, m.
    pub hits: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub body: String,
    pub at: [f64; 3],
    /// Its place's star map entry; `None` for a spot of bare ground.
    pub place: Option<String>,
    /// What to call it.
    pub name: String,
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
    /// The air around the ship, kg/m³.
    air: f64,
    /// The last [`FELT`] seconds as the game sent them.
    felt: VecDeque<Sample>,
    /// What the G-meter shows in steady flight, G ([`Tracker::fly`]).
    hold: Option<f64>,
    target: Option<Target>,
    track: Vec<V3>,
    /// When it began, s.
    since: f64,
    /// The ones before it, until they are taken.
    done: Vec<Flown>,
    /// Another track, not the last one gone on.
    track_id: u32,
    miss: Option<Miss>,
    /// It said brake, and the ship is not slow yet.
    braking: bool,
    /// The last height to travel at, and when that was worked out, s.
    travel: Option<(f64, Option<Height>)>,
    /// Where on the way down to the target it said one is.
    phase: Option<Phase>,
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
        self.leave_track(true);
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
        self.air = f64::from(i.atmospheric_density);
        self.fly(Sample {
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

    /// The G-meter has the engines' whole pull, and with it what only holds
    /// the ship up. Left in, a turn at cruise looked done as fast as the nose
    /// turned, though the ship slid on: 500 m off in one flight of 50 km.
    ///
    /// How much that is depends on the body and the height (recorded: from
    /// 0.2 to 1.0 G), so steady flight tells it.
    fn fly(&mut self, mut s: Sample) {
        if self.felt.back().is_some_and(|b| s.t - b.t > STEP) {
            self.felt.clear();
        }
        while self.felt.front().is_some_and(|f| s.t - f.t > FELT) {
            self.felt.pop_front();
        }
        self.felt.push_back(s);
        let first = self.felt[0];
        let took = s.t - first.t;
        if s.altitude.is_some() && took > FELT * 0.7 {
            let felt = self.felt.iter().map(|f| f.g).sum::<f64>() / self.felt.len() as f64;
            let faster = (level_speed(&s) - level_speed(&first)) / took;
            let climb = (s.vsi - first.vsi) / took;
            let nose = angle_diff(s.heading, first.heading) / took;
            // Still sliding after a turn is not steady, though the nose is.
            let slides = (self.nav.track()).is_some_and(|t| angle_diff(s.heading, t).abs() > 4.0);
            if faster.abs() < STEADY
                && climb.abs() < STEADY
                && nose.abs() < STEADY_NOSE
                && (!slides || self.hold.is_none())
            {
                let dt = self.last.map_or(0.0, |l| s.t - l.t).clamp(0.0, 1.0);
                self.hold = Some(self.hold.map_or(felt, |h| h + (felt - h) * dt));
            }
            if let Some(hold) = self.hold {
                // What neither holds it up nor makes it faster turns it.
                let up = hold * G + climb;
                let turns = (felt * G).powi(2) - up * up - faster * faster;
                // The navigator takes out the last frame's change of speed.
                let frame = self
                    .last
                    .map_or(0.0, |l| (s.speed - l.speed) / (s.t - l.t).max(1e-3));
                s.g = (turns.max(0.0) + frame * frame).sqrt() / G;
            }
        }
        self.sample(s);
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
        self.leave_track(true);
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
        self.leave_track(true);
    }

    /// The game's display says so, about every second. `false`: it is not
    /// where the ship can be (another height, or on a quantum jump).
    pub fn seen(&mut self, ground: &Ground, at: V3) -> bool {
        let high = Geo::from_fixed(at).r - ground.radius;
        let fits = (self.last)
            .and_then(|s| Some((high - s.altitude?).abs() < SEEN_HIGH + s.vsi.abs()))
            .unwrap_or(false);
        if !fits || self.left.is_some() {
            return false;
        }
        // From one reading to the next it has nothing to tell.
        let kept = self.miss.filter(|_| self.sure < SEEN * 4.0);
        self.fix(ground, at, SEEN);
        self.miss = kept.or(self.miss);
        self.leave_track(false);
        true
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
    }

    /// Where one is, is not known any more: a quantum jump, or out in space.
    pub fn lose(&mut self) {
        if self.ground.is_none() {
            return;
        }
        self.end_track();
        self.nav = Navigator::default();
        self.ground = None;
        self.hold = None;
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
        self.phase = None;
        self.travel = None;
        self.aim();
    }

    /// A spot picked on a globe seen from afar lies on the body's radius: put
    /// it on the ground. Places know how high they are. `height` has the
    /// ground's at a point of the body the target is on.
    pub fn settle(&mut self, height: &dyn Fn(V3) -> f64) {
        let (Some(ground), Some(target)) = (&self.ground, &mut self.target) else {
            return;
        };
        if target.place.is_some() || target.body != ground.id {
            return;
        }
        let from = Geo::from_fixed(target.at).r;
        let to = ground.radius + height(target.at);
        if from > 0.0 && (to - from).abs() > 1.0 {
            target.at = target.at.map(|x| x * to / from);
            self.aim();
        }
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
        let closing = self.closing(bearing);
        Some(Way {
            distance,
            bearing,
            turn: flying.map(|s| sc_nav_geo::angle_diff(bearing, s.heading)),
            arrival: (closing > 5.0)
                .then_some(distance / closing)
                .or_else(|| self.above(distance).map(|(high, down)| high / down)),
        })
    }

    /// How fast the ship comes nearer to what lies that way, m/s.
    fn closing(&self, bearing: f64) -> f64 {
        (self.last.filter(|s| s.altitude.is_some())).map_or(0.0, |s| {
            let along = self.nav.track().unwrap_or(s.heading);
            level_speed(&s) * angle_diff(bearing, along).to_radians().cos()
        })
    }

    /// Over the target, and sinking to it: how high and how fast.
    fn above(&self, distance: f64) -> Option<(f64, f64)> {
        let (ground, to) = (self.ground.as_ref()?, self.target.as_ref()?);
        let s = self.last?;
        let high = s.altitude? - (Geo::from_fixed(to.at).r - ground.radius);
        (high > 0.0 && distance < high.max(OVER) && s.vsi < -SINKING).then_some((high, -s.vsi))
    }

    /// How to stop at the target, with what slows the ship and the body's
    /// air. Once it says so it goes on saying brake until the ship is there or
    /// comes no closer.
    pub fn stop(&mut self, ship: &Ship, body: ByHeight) -> Option<Stop> {
        let there = self.way().filter(|_| ship.engines > 0.0)?;
        let s = self.last.filter(|s| s.altitude.is_some())?;
        let altitude = s.altitude?;
        let air = Air::new(altitude, self.air, body);
        let to = Geo::from_fixed(self.target.as_ref()?.at).r - self.ground.as_ref()?.radius;
        // From here to there the way goes down evenly.
        let level = |speed: f64| {
            let down = |way: f64| (altitude - to) * (way / there.distance.max(1.0)).min(1.0);
            let pull = |_: f64, dense: f64| ship.pull(dense, 0.0);
            ship.stopping(speed, REACTION, FAR, |way| air.below(down(way)), pull)
        };
        // As brakes that are always as strong and take the ship as far.
        let closing = self.closing(there.bearing);
        let brakes = (level(closing).filter(|_| closing > 0.0)).map_or(ship.engines, |way| {
            closing * closing / (2.0 * (way - closing * REACTION).max(1.0))
        });
        let g = self.nav.guidance(brakes, REACTION)?;
        let mut stop = Stop {
            brake: match g.cue {
                Cue::Cruise => Brake::Later,
                Cue::Prepare => Brake::Soon,
                Cue::Brake => Brake::Now,
                Cue::Arrived => Brake::There,
                Cue::NotClosing => Brake::Away,
            },
            in_s: (g.eta_s.and(g.time_to_brake_s)).map(|s| s.max(0.0)),
            way: g.stop_distance_m,
        };
        // Over the target the way that counts is the one down.
        if let Some((high, down)) = self.above(there.distance) {
            let pull = |_: f64, dense: f64| ship.pull(dense, 1.0);
            let way =
                (ship.stopping(down, REACTION, FAR, |way| air.below(way), pull)).unwrap_or(FAR);
            let in_s = ((high - way) / down).max(0.0);
            if stop.in_s.is_none_or(|t| in_s < t) {
                stop = Stop {
                    brake: match in_s {
                        0.0 => Brake::Now,
                        t if t < 10.0 => Brake::Soon,
                        _ => Brake::Later,
                    },
                    in_s: Some(in_s),
                    way,
                };
            }
        }
        // Over it and still fast, there is as much to brake as before it.
        let near = there.distance < OVER;
        if self.braking && near && s.speed > SLOW && stop.brake != Brake::Now {
            stop = Stop {
                brake: Brake::Now,
                in_s: Some(0.0),
                way: level(s.speed).unwrap_or(FAR),
            };
        }
        self.braking = stop.brake == Brake::Now;
        Some(stop)
    }

    /// The height that gets this ship to the target the soonest, or that it
    /// is time to go down; `None` where the body's air slows nothing, or the
    /// target is close by. `height` has the ground's at a point of the body.
    pub fn travel(
        &mut self,
        ship: &Ship,
        body: ByHeight,
        height: Option<&dyn Fn(V3) -> f64>,
    ) -> Option<Height> {
        let s = self.last?;
        let before = match self.travel {
            Some((t, said)) if (0.0..TRAVEL_EVERY).contains(&(s.t - t)) => return said,
            said => said.and_then(|(_, h)| Some(h?.high)),
        };
        let said = self.travel_from(&s, ship, body, height, before);
        self.travel = Some((s.t, said));
        said
    }

    fn travel_from(
        &self,
        s: &Sample,
        ship: &Ship,
        body: ByHeight,
        height: Option<&dyn Fn(V3) -> f64>,
        before: Option<f64>,
    ) -> Option<Height> {
        let (altitude, radius) = (s.altitude?, self.ground.as_ref()?.radius);
        let way = self.way().filter(|w| w.distance > TRAVEL_LEAST)?;
        body?;
        let from = self.nav.position()?;
        let to = Geo::from_fixed(self.target.as_ref()?.at).r - radius;
        let middle = way.distance - 2.0 * GROUND_ENDS;
        let points = (middle / GROUND_EVERY).clamp(1.0, GROUND_MOST) as usize;
        let ground = height.map_or(to, |height| {
            (0..=points)
                .map(|n| GROUND_ENDS + middle * n as f64 / points as f64)
                .map(|far| height(from.step(way.bearing, far / radius).to_fixed()))
                .fold(to, f64::max)
        });
        let trip = travel::Trip {
            from: altitude,
            to,
            distance: way.distance,
            speed: self.closing(way.bearing).max(0.0),
            floor: ground + OVER_GROUND,
            radius,
        };
        travel::best(ship, &Air::new(altitude, self.air, body), &trip, before)
    }

    /// The way down to the target. `height` has the ground's at a point of
    /// the body.
    pub fn approach(
        &mut self,
        ship: &Ship,
        body: ByHeight,
        height: &dyn Fn(V3) -> f64,
    ) -> Option<Approach> {
        let said = self.approach_from(ship, body, height);
        self.phase = said.as_ref().map(|a| a.phase);
        said
    }

    fn approach_from(
        &self,
        ship: &Ship,
        body: ByHeight,
        height: &dyn Fn(V3) -> f64,
    ) -> Option<Approach> {
        let s = self.last.filter(|s| !s.landed)?;
        let (altitude, radius) = (s.altitude?, self.ground.as_ref()?.radius);
        let way = self.way()?;
        let from = self.nav.position()?;
        let flying = approach::Flying {
            altitude,
            radar: s.radar.filter(|r| *r < MEASURED),
            level: level_speed(&s),
            vsi: s.vsi,
            closing: self.closing(way.bearing),
            to: Geo::from_fixed(self.target.as_ref()?.at).r - radius,
            distance: way.distance,
            sure: self.sure,
        };
        // As far beside the way as the ship may be.
        let sides: &[f64] = if self.sure < LOW_SURE {
            &[0.0]
        } else {
            &[-1.0, 0.0, 1.0]
        };
        let ground = |far: f64| {
            let at = from.step(way.bearing, far / radius);
            let along = if far > 0.0 {
                at.bearing_to(&from) + 180.0
            } else {
                way.bearing
            };
            (sides.iter())
                .map(|side| height(at.step(along + 90.0, side * self.sure / radius).to_fixed()))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let air = Air::new(altitude, self.air, body);
        approach::approach(ship, &air, &flying, self.phase, ground)
    }

    /// The ground along the way the ship flies, or to the target while it
    /// stands. `height` has the ground's at a point of the body.
    pub fn ahead(&self, height: &dyn Fn(V3) -> f64) -> Option<Ahead> {
        let radius = self.ground.as_ref()?.radius;
        let from = self.nav.position()?;
        let s = self.last?;
        let altitude = s.altitude?;
        let level = level_speed(&s);
        let way = self.way();
        let flies = level > 20.0;
        let bearing = if flies {
            self.nav.track().unwrap_or(s.heading)
        } else {
            way.as_ref()?.bearing
        };
        let mut reach = (level * LOOK).clamp(LOOK_LEAST, LOOK_MOST);
        // Towards the target, a little past it and no further.
        if let Some(way) = way
            && angle_diff(way.bearing, bearing).abs() < 20.0
        {
            reach = reach.min(way.distance * 1.1).max(LOOK_LEAST / 2.0);
        }
        let step = reach / (LOOK_POINTS - 1) as f64;
        // Ground counts so far ahead, and so near the way.
        let lands = way.is_some_and(|w| w.distance < LOW_LANDS);
        let (within, clear) = if level > LANDING {
            (f64::INFINITY, CLEAR)
        } else if flies && self.sure < LOW_SURE && !lands {
            (level * LOW_SOON, LOW_CLEAR)
        } else {
            (0.0, 0.0)
        };
        let climb = if flies { s.vsi / level } else { 0.0 };
        let mut out = Ahead {
            step,
            ground: Vec::with_capacity(LOOK_POINTS),
            peaks: Vec::with_capacity(LOOK_POINTS),
            ship: Vec::with_capacity(LOOK_POINTS),
            hits: None,
        };
        for n in 0..LOOK_POINTS {
            let far = step * n as f64;
            let at = from.step(bearing, far / radius);
            let along = if far > 0.0 {
                at.bearing_to(&from) + 180.0
            } else {
                bearing
            };
            let ground = height(at.to_fixed());
            let peak = [-1.0, -0.5, 0.5, 1.0]
                .map(|side| height(at.step(along + 90.0, side * self.sure / radius).to_fixed()))
                .into_iter()
                .fold(ground, f64::max);
            let ship = altitude + climb * far;
            // Below it the ship measures the ground itself: it is not in it.
            if n > 0 && far <= within && out.hits.is_none() && ship < peak + clear {
                out.hits = Some(far);
            }
            out.ground.push(ground);
            out.peaks.push(peak);
            out.ship.push(ship);
        }
        Some(out)
    }

    /// Whether the position is known well enough for [`Tracker::impact`].
    pub fn placed(&self) -> bool {
        self.sure < LOW_SURE && self.nav.position().is_some()
    }

    /// Where the ship flies into the ground within `reach` m, straight on as
    /// it flies now, drift included. The outer `None`: that cannot be told.
    /// `height` has the ground's at a point of the body.
    pub fn impact(&self, reach: f64, height: &dyn Fn(V3) -> f64) -> Option<Option<Impact>> {
        let s = self.last.filter(|s| !s.landed && s.speed > SLOW)?;
        let (altitude, radius) = (s.altitude?, self.ground.as_ref()?.radius);
        let from = self.nav.position().filter(|_| self.placed())?;
        let level = level_speed(&s);
        let bearing = match self.nav.track() {
            Some(track) => track,
            None if level > SLOW => return None,
            None => s.heading,
        };
        // Low over it the ship measures the ground: the map is off by so much.
        let off = (s.radar.filter(|r| *r < MEASURED))
            .map_or(0.0, |r| altitude - r - height(from.to_fixed()))
            .clamp(-MAP_OFF, MAP_OFF);
        let ground = |far: f64| {
            let at = from.step(bearing, far / radius).to_fixed();
            (at, height(at) + off)
        };
        let step = (s.speed / 10.0).clamp(10.0, 100.0);
        let steps = (reach / step) as usize;
        Some((1..=steps).find_map(|n| {
            let way = step * n as f64;
            let far = way * level / s.speed;
            // Straight on, while the ground curves away.
            let ship = altitude + way * s.vsi / s.speed + far * far / (2.0 * radius);
            let (at, high) = ground(far);
            (ship <= high).then(|| {
                let slope = (high - ground(far - SLOPE).1) / SLOPE;
                Impact {
                    at,
                    way,
                    speed: s.speed,
                    hard: (level * slope - s.vsi) / slope.hypot(1.0),
                    down: -s.vsi / s.speed,
                    altitude,
                    air: self.air,
                }
            })
        }))
    }

    /// The way flown since the position is known: which track it is, and its
    /// points from the one numbered `from` on (all of another track).
    pub fn track(&self, id: u32, from: usize) -> (u32, &[V3]) {
        let from = if id == self.track_id { from } else { 0 };
        (self.track_id, &self.track[from.min(self.track.len())..])
    }
}

/// Over the ground, m/s.
fn level_speed(s: &Sample) -> f64 {
    (s.speed * s.speed - s.vsi * s.vsi).max(0.0).sqrt()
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
    fn what_the_display_says_sets_it_right() {
        let mut t = flown();
        // It slid: a kilometre north of where it seems to be, and drifting on.
        let at = |north: f64| {
            let (lat, lon, r) = (north / R, 20_000.0 / R, R + 100.0);
            [
                r * lat.cos() * lon.cos(),
                r * lat.cos() * lon.sin(),
                r * lat.sin(),
            ]
        };
        assert!(t.seen(&ground(), at(1_000.0)));
        let here = t.state().unwrap();
        assert!(gap(here.at, at(1_000.0)) < 1.0 && here.sure == SEEN);
        let miss = t.miss().unwrap();
        assert!((miss.off - 1_000.0).abs() < 40.0, "{}", miss.off);
        let points = t.track(0, 0).1.len();
        // A second on it is due north, though the nose points east.
        t.sample(flying(101.0, 200.0, 90.0));
        assert!(t.seen(&ground(), at(1_200.0)));
        assert_eq!(t.miss(), Some(miss));
        assert_eq!(t.track(0, 0).1.len(), points);
        assert!(angle_diff(t.nav.track().unwrap(), 0.0).abs() < 1.0);
        // As high as the ship is not.
        let up = at(1_200.0).map(|x| x * 1.01);
        assert!(!t.seen(&ground(), up));
        assert_eq!(t.state().unwrap().at, t.position().unwrap());
        assert!(gap(t.state().unwrap().at, at(1_200.0)) < 1.0);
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
            name: "B".into(),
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

    fn bound(east: f64) -> Tracker {
        let mut t = flown();
        t.fly_to(Some(Target {
            body: "moon".into(),
            at: spot("b", east).at,
            place: None,
            name: String::new(),
        }));
        t
    }

    /// East for 100 s, then the nose goes north for five, at so many G; it
    /// takes `hold` G to stay up. How far north the ship gets, m.
    fn turned(hold: f64, g: f64) -> f64 {
        let mut t = Tracker::default();
        t.entered(Some(spot("a", 0.0)));
        t.fly(landed(0.0));
        t.here(&ground(), spot("a", 0.0).at);
        for n in 1..=1050 {
            let (heading, g) = if n > 1000 { (0.0, g) } else { (90.0, hold) };
            t.fly(Sample {
                g,
                ..flying(f64::from(n) * 0.1, 200.0, heading)
            });
        }
        t.state().unwrap().at[2]
    }

    #[test]
    fn what_holds_it_up_does_not_turn_it() {
        for hold in [0.2, 1.0] {
            // No more than it takes to stay up: it slides straight on.
            assert!(turned(hold, hold).abs() < 5.0, "{}", turned(hold, hold));
            // 1.7 G of the 2 and more push it round.
            let north = turned(hold, f64::hypot(hold, 1.7));
            assert!((60.0..300.0).contains(&north), "{north}");
        }
    }

    #[test]
    fn falling_does_not_turn_it() {
        // The engines let it fall: the G-meter shows nothing at all.
        let mut t = Tracker::default();
        t.entered(Some(spot("a", 0.0)));
        t.fly(landed(0.0));
        t.here(&ground(), spot("a", 0.0).at);
        for n in 1..=1030 {
            let falls = (f64::from(n - 1000) * 0.1).max(0.0);
            let vsi = -falls * G;
            t.fly(Sample {
                vsi,
                g: if falls > 0.0 { 0.0 } else { 1.0 },
                ..flying(
                    f64::from(n) * 0.1,
                    f64::hypot(200.0, vsi),
                    if n > 1000 { 0.0 } else { 90.0 },
                )
            });
        }
        let north = t.state().unwrap().at[2];
        assert!(north < 60.0, "{north}");
    }

    #[test]
    fn a_push_forwards_does_not_turn_it() {
        let mut t = Tracker::default();
        t.entered(Some(spot("a", 0.0)));
        t.fly(landed(0.0));
        t.here(&ground(), spot("a", 0.0).at);
        // Cruising, then a second at 2 G ahead with the nose turned north.
        for n in 1..=1030 {
            let push = (f64::from(n - 1000) * 0.1).clamp(0.0, 1.0);
            let pushes = push > 0.0 && push < 1.0;
            t.fly(Sample {
                g: if pushes { f64::hypot(1.0, 2.0) } else { 1.0 },
                ..flying(
                    f64::from(n) * 0.1,
                    200.0 + push * 2.0 * G,
                    if n > 1000 { 0.0 } else { 90.0 },
                )
            });
        }
        let north = t.state().unwrap().at[2];
        assert!(north < 100.0, "{north}");
    }

    #[test]
    fn it_says_when_to_brake() {
        // 200 m/s and 10 m/s²: 2 km to stop, and 400 m until one does.
        let mut t = bound(40_000.0);
        let stop = t.stop(&brakes(10.0), None).unwrap();
        assert_eq!(stop.brake, Brake::Later);
        assert!((stop.way - 2_400.0).abs() < 1.0);
        assert!((stop.in_s.unwrap() - 88.0).abs() < 1.0);
        assert_eq!(
            bound(23_500.0).stop(&brakes(10.0), None).unwrap().brake,
            Brake::Soon
        );
        let mut t = bound(22_000.0);
        let stop = t.stop(&brakes(10.0), None).unwrap();
        assert_eq!((stop.brake, stop.in_s), (Brake::Now, Some(0.0)));
        // Slowing down does not take it back.
        t.sample(flying(100.1, 100.0, 90.0));
        assert_eq!(t.stop(&brakes(10.0), None).unwrap().brake, Brake::Now);
        // Flown past.
        let stop = bound(5_000.0).stop(&brakes(10.0), None).unwrap();
        assert_eq!((stop.brake, stop.in_s), (Brake::Away, None));
        assert_eq!(bound(40_000.0).stop(&brakes(0.0), None), None);
        assert_eq!(flown().stop(&brakes(10.0), None), None);
    }

    #[test]
    fn over_the_target_it_brakes_the_fall() {
        // The target is 400 m high, right below.
        let falling = |altitude: f64, vsi: f64| {
            let mut t = bound(20_000.0);
            t.sample(Sample {
                altitude: Some(altitude),
                vsi,
                ..flying(116.0, -vsi, 90.0)
            });
            t.here(
                &ground(),
                spot("b", 20_000.0).at.map(|x| x * (1.0 + altitude / R)),
            );
            t
        };
        let mut t = falling(10_400.0, -200.0);
        assert!((t.way().unwrap().arrival.unwrap() - 50.0).abs() < 0.1);
        // 20 m/s² less a fifth: 1250 m, and 400 m until it brakes.
        let stop = t.stop(&brakes(20.0), None).unwrap();
        assert_eq!(stop.brake, Brake::Later);
        assert!((stop.way - 1_650.0).abs() < 2.0, "{}", stop.way);
        assert!((stop.in_s.unwrap() - 41.75).abs() < 0.1);
        let mut t = falling(2_000.0, -200.0);
        assert_eq!(t.stop(&brakes(20.0), None).unwrap().brake, Brake::Now);
        // It holds until the ship is slow.
        t.sample(Sample {
            altitude: Some(1_980.0),
            vsi: -40.0,
            ..flying(116.1, 40.0, 90.0)
        });
        assert_eq!(t.stop(&brakes(20.0), None).unwrap().brake, Brake::Now);
        t.sample(Sample {
            altitude: Some(1_979.0),
            ..flying(116.2, 3.0, 90.0)
        });
        assert_ne!(t.stop(&brakes(20.0), None).unwrap().brake, Brake::Now);
        // Hanging over it there is nothing to brake.
        assert_ne!(
            falling(2_500.0, 0.0)
                .stop(&brakes(20.0), None)
                .unwrap()
                .brake,
            Brake::Now
        );
    }

    #[test]
    fn a_picked_spot_is_put_on_the_ground() {
        let mut t = flown();
        let far = |t: &Tracker| t.way().unwrap().distance;
        let high = |t: &Tracker| Geo::from_fixed(t.target().unwrap().at).r - R;
        let pick = |place: Option<&str>, body: &str| Target {
            body: body.into(),
            at: spot("b", 40_000.0).at.map(|x| x * R / (R + 400.0)),
            place: place.map(Into::into),
            name: "Spot".into(),
        };
        t.fly_to(Some(pick(None, "moon")));
        let before = far(&t);
        assert!(high(&t).abs() < 1.0);
        t.settle(&|_| 2_500.0);
        assert!((high(&t) - 2_500.0).abs() < 1.0);
        assert!((far(&t) - before).abs() < 1.0);
        // Again and again: it stays there.
        t.settle(&|_| 2_500.0);
        assert!((high(&t) - 2_500.0).abs() < 1.0);
        // A place knows better, and this is not the other body's ground.
        for to in [pick(Some("b"), "moon"), pick(None, "other")] {
            t.fly_to(Some(to));
            t.settle(&|_| 2_500.0);
            assert!(high(&t).abs() < 1.0);
        }
    }

    #[test]
    fn it_knows_where_the_ship_hits_the_ground() {
        // East at 200 m/s, 500 m over flat ground, and a slope 3 km on.
        let mut t = flown();
        let high = spot("b", 0.0).at.map(|x| x * (R + 500.0) / (R + 400.0));
        let at = |time: f64| Sample {
            altitude: Some(500.0),
            radar: Some(500.0),
            ..flying(time, 200.0, 90.0)
        };
        t.sample(at(100.1));
        t.here(&ground(), high);
        t.sample(at(100.2));
        let slope = |p: V3| (Geo::from_fixed(p).lon * R - 3_000.0).clamp(0.0, 900.0);
        let hit = t.impact(10_000.0, &slope).unwrap().unwrap();
        assert!((3_400.0..3_600.0).contains(&hit.way), "{hit:?}");
        // One in one: 200 m/s along, 141 into it.
        assert!((130.0..145.0).contains(&hit.hard), "{hit:?}");
        assert_eq!(t.impact(2_000.0, &slope), Some(None));
        assert_eq!(t.impact(10_000.0, &|_| 0.0), Some(None));
        // Sinking at 20 m/s: 5 km, and half a one more as the ground curves.
        t.sample(Sample {
            vsi: -20.0,
            ..at(100.3)
        });
        let soft = t.impact(12_000.0, &|_| 0.0).unwrap().unwrap();
        assert!(
            (5_400.0..5_700.0).contains(&soft.way) && soft.hard < 21.0,
            "{soft:?}"
        );
        // At 5 m/s the ground curves away faster than the ship sinks.
        t.sample(Sample {
            vsi: -5.0,
            ..at(100.4)
        });
        assert_eq!(t.impact(90_000.0, &|_| 0.0), Some(None));
        // Not where the position is a guess.
        t.sure = 500.0;
        assert_eq!(t.impact(10_000.0, &slope), None);
    }

    /// Always as strong, whatever the air.
    fn brakes(engines: f64) -> Ship {
        Ship {
            engines,
            up: engines,
            ahead: engines,
            top: 1_000.0,
            combat: 250.0,
            drag: 0.0,
            left: [1.0; 9],
            dense: 1.0,
        }
    }

    #[test]
    fn air_on_the_way_down_brakes_too() {
        let ship = Ship {
            drag: 0.000_73,
            ..brakes(10.0)
        };
        let mut t = bound(40_000.0);
        let bare = t.stop(&ship, None).unwrap().way;
        t.air = 1.0;
        let thick = t.stop(&ship, None).unwrap().way;
        assert!((bare - 2_400.0).abs() < 1.0 && thick < 1_600.0, "{thick}");
        // The body's air is what the ship measures here, whatever its data say.
        let body = |_: f64| 0.8;
        let known = t.stop(&ship, Some(&body)).unwrap().way;
        assert!((known - thick).abs() < 1.0, "{known} {thick}");
    }

    #[test]
    fn the_height_to_travel_at_clears_a_ridge_on_the_way() {
        let ship = Ship {
            drag: 0.000_73,
            ..brakes(40.0)
        };
        let body = |high: f64| 1.2 * (-high / 9_000.0).exp();
        let high = |ground: &dyn Fn(V3) -> f64| {
            let mut t = bound(40_000.0);
            t.travel(&ship, Some(&body), Some(ground)).unwrap().high
        };
        let flat = high(&|_| 0.0);
        let over = high(&ridge(30_000.0, flat + 3_000.0));
        assert!(over >= flat + 3_000.0 + OVER_GROUND, "{flat} {over}");
        // Three kilometres before the target it is no matter any more.
        let mut near = bound(23_000.0);
        assert_eq!(near.travel(&ship, Some(&body), None), None);
    }

    /// Flat, but for a ridge north to south so far east.
    fn ridge(east: f64, high: f64) -> impl Fn(V3) -> f64 {
        move |p: V3| {
            let there = p[1].atan2(p[0]) * R;
            if (there - east).abs() < 400.0 {
                high
            } else {
                0.0
            }
        }
    }

    #[test]
    fn it_sees_the_ground_ahead() {
        // 100 m up at 200 m/s: 45 s are 9 km.
        let ahead = bound(60_000.0).ahead(&ridge(25_000.0, 500.0)).unwrap();
        assert!((ahead.step * (ahead.ground.len() - 1) as f64 - 9_000.0).abs() < 1.0);
        assert_eq!((ahead.ground[0], ahead.ship[0]), (0.0, 100.0));
        let hits = ahead.hits.unwrap();
        assert!((hits - 4_700.0).abs() < 250.0, "{hits}");
        // Over it, or before it, there is nothing in the way.
        let over = bound(60_000.0).ahead(&ridge(25_000.0, 50.0)).unwrap();
        assert_eq!(over.hits, None);
        let past = bound(23_000.0).ahead(&ridge(25_000.0, 500.0)).unwrap();
        assert_eq!(past.hits, None);
        // Climbing over it.
        let mut t = bound(60_000.0);
        t.sample(Sample {
            vsi: 30.0,
            ..flying(100.1, 200.0, 90.0)
        });
        assert_eq!(t.ahead(&ridge(25_000.0, 500.0)).unwrap().hits, None);
    }

    #[test]
    fn low_and_slow_only_what_is_near_counts() {
        // 40 m/s: 12 s are 480 m, and the ridge begins 200 m short of it.
        let hits = |to: f64, ridge_at: f64, seen: bool| {
            let mut t = bound(to);
            t.sample(flying(100.1, 40.0, 90.0));
            if seen {
                assert!(t.seen(&ground(), t.position().unwrap()));
            }
            t.ahead(&ridge(ridge_at, 500.0)).unwrap().hits
        };
        assert!(hits(60_000.0, 20_500.0, true).is_some());
        assert_eq!(hits(60_000.0, 21_500.0, true), None);
        // Not where the position is unsure, nor where one is to land.
        assert_eq!(hits(60_000.0, 20_500.0, false), None);
        assert_eq!(hits(20_800.0, 20_500.0, true), None);
    }

    #[test]
    fn a_mountain_beside_the_way_may_be_in_it() {
        // Half a kilometre north of the way, as far as it may be off.
        let peak = |p: V3| if p[2] > 250.0 { 900.0 } else { 0.0 };
        let ahead = bound(60_000.0).ahead(&peak).unwrap();
        assert_eq!((ahead.ground[9], ahead.peaks[9]), (0.0, 900.0));
        assert!(ahead.hits.is_some());
    }

    #[test]
    fn the_player_knows_best() {
        let mut t = flown();
        t.here(&ground(), spot("b", 20_300.0).at);
        assert!((t.miss().unwrap().off - 300.0).abs() < 40.0);
        assert_eq!(t.state().unwrap().sure, 30.0);
    }
}
