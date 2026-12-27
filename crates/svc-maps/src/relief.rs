//! How high the ground of a planet or moon is all around it, for the globe.

use anyhow::Context;
use rayon::prelude::*;
use sc_holotable::asset::AssetSource;
use sc_holotable::locations::Body;
use sc_holotable::surface::{Ecosystems, Surface};
use serde::{Deserialize, Serialize};

/// Raise it when a relief would come out different, like
/// [`MAP_REV`](crate::MAP_REV).
pub const RELIEF_REV: u32 = 1;

/// Heights around the body, and from pole to pole.
const WIDE: usize = 2048;
const HIGH: usize = WIDE / 2;
/// Each height is the mean of this many by as many: single points of rough
/// ground would be noise.
const FINE: usize = 2;
/// So much of the ground is lower than `low`, and higher than `high`: one
/// deep crater must not make the rest of a body all one shade.
const BEYOND: f64 = 0.02;

/// Heights on a grid of longitude and latitude, in the body's own frame. The
/// first row is at the north pole (+z), the first column begins at +x, and
/// the next ones go towards +y.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Relief {
    pub wide: u32,
    pub high: u32,
    /// The body's radius, m.
    pub radius: f32,
    /// What the lowest and the highest number in `heights` stand for, m from
    /// `radius`.
    pub floor: f32,
    pub ceiling: f32,
    /// Between these lies nearly all of the ground, m.
    pub usual: [f32; 2],
    /// `wide * high` numbers of 16 bits, low byte first.
    pub heights: Vec<u8>,
}

impl Relief {
    /// All of it as bytes, for the page: `wide` and `high` as whole numbers
    /// of 32 bits; `radius`, `floor`, `ceiling` and `usual` as floats of 32
    /// bits; then the heights.
    pub fn packed(&self) -> Vec<u8> {
        let [low, high] = self.usual;
        let mut out = Vec::with_capacity(28 + self.heights.len());
        out.extend([self.wide, self.high].iter().flat_map(|n| n.to_le_bytes()));
        let lengths = [self.radius, self.floor, self.ceiling, low, high];
        out.extend(lengths.iter().flat_map(|m| m.to_le_bytes()));
        out.extend(&self.heights);
        out
    }
}

/// A body's relief; `None` for one without ground, like a gas giant or
/// ArcCorp. Blocking for some seconds, on half the processor's cores.
pub fn build_relief(assets: &AssetSource, body: &Body) -> anyhow::Result<Option<Relief>> {
    let ecosystems = Ecosystems::build(assets).context("reading the ecosystems")?;
    let surface = Surface::read(assets, &ecosystems, body)
        .with_context(|| format!("reading the ground of {}", body.short_id()))?;
    let Some(surface) = surface else {
        return Ok(None);
    };
    let radius = surface.radius();
    crate::on_half_the_cores(|| Some(relief(radius, |p| surface.height(p))))
}

/// The way to a spot of the grid, in steps of it from the north pole's row
/// and the first column's edge.
fn way(x: f64, y: f64) -> [f64; 3] {
    let (east, down) = (
        x / WIDE as f64 * std::f64::consts::TAU,
        y / HIGH as f64 * std::f64::consts::PI,
    );
    [down.sin() * east.cos(), down.sin() * east.sin(), down.cos()]
}

fn relief(radius: f64, height: impl Fn([f64; 3]) -> f64 + Sync) -> Relief {
    let part = |k: usize| (k as f64 + 0.5) / FINE as f64;
    let metres: Vec<f64> = (0..WIDE * HIGH)
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i % WIDE) as f64, (i / WIDE) as f64);
            let sum: f64 = (0..FINE * FINE)
                .map(|k| height(way(x + part(k % FINE), y + part(k / FINE))))
                .sum();
            sum / (FINE * FINE) as f64
        })
        .collect();
    let (floor, ceiling) =
        (metres.iter()).fold((f64::MAX, f64::MIN), |(lo, hi), &m| (lo.min(m), hi.max(m)));
    let span = (ceiling - floor).max(1e-3);
    let steps: Vec<u16> = (metres.iter())
        .map(|m| ((m - floor) / span * f64::from(u16::MAX)).round() as u16)
        .collect();
    let metre = |step: u16| (floor + f64::from(step) / f64::from(u16::MAX) * span) as f32;
    Relief {
        wide: WIDE as u32,
        high: HIGH as u32,
        radius: radius as f32,
        floor: floor as f32,
        ceiling: (floor + span) as f32,
        usual: usual(&steps).map(metre),
        heights: steps.iter().flat_map(|s| s.to_le_bytes()).collect(),
    }
}

/// The heights that all but [`BEYOND`] of the ground at either end lie
/// between. A row near a pole is little ground.
fn usual(steps: &[u16]) -> [u16; 2] {
    let mut ground = vec![0.0; usize::from(u16::MAX) + 1];
    for (row, steps) in steps.chunks(WIDE).enumerate() {
        let size = ((row as f64 + 0.5) / HIGH as f64 * std::f64::consts::PI).sin();
        for &s in steps {
            ground[usize::from(s)] += size;
        }
    }
    let all: f64 = ground.iter().sum();
    [BEYOND, 1.0 - BEYOND].map(|part| {
        let mut below = 0.0;
        let at = ground.iter().position(|g| {
            below += g;
            below >= all * part
        });
        at.unwrap_or(0) as u16
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(r: &Relief, x: usize, y: usize) -> f32 {
        let i = (y * WIDE + x) * 2;
        let step = u16::from_le_bytes([r.heights[i], r.heights[i + 1]]);
        r.floor + f32::from(step) / 65535.0 * (r.ceiling - r.floor)
    }

    #[test]
    fn north_is_up_and_east_goes_from_x_to_y() {
        // Higher to the north, and most of all towards +y.
        let r = relief(1000.0, |[_, y, z]| 100.0 * z + 300.0 * y);
        assert!((at(&r, 0, 0) - 100.0).abs() < 1.0, "the north pole");
        assert!((at(&r, 9, HIGH - 1) + 100.0).abs() < 2.0, "the south pole");
        assert!(at(&r, 0, HIGH / 2).abs() < 2.0, "+x");
        assert!((at(&r, WIDE / 4, HIGH / 2) - 300.0).abs() < 1.0, "+y");
        assert!((at(&r, WIDE / 4 * 3, HIGH / 2) + 300.0).abs() < 1.0, "-y");
    }

    #[test]
    fn one_deep_hole_does_not_count_as_usual() {
        let r = relief(
            1000.0,
            |[x, _, z]| if x > 0.9999 { -9000.0 } else { 50.0 * z },
        );
        assert!(r.floor < -8000.0);
        assert!(r.usual[0] > -51.0 && r.usual[0] < -45.0, "{:?}", r.usual);
        assert!(r.usual[1] > 45.0 && r.usual[1] < 51.0, "{:?}", r.usual);
    }

    #[test]
    fn a_smooth_ball_has_a_relief_too() {
        let r = relief(1000.0, |_| 5.0);
        assert_eq!(at(&r, 3, 3), 5.0);
        assert_eq!(r.packed().len(), 28 + WIDE * HIGH * 2);
    }
}
