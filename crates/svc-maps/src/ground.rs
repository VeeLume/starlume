//! The ground a place on a planet or moon stands on: how high it is anywhere
//! around the place, in the place's own frame.

use anyhow::Context;
use sc_holotable::asset::{AssetSource, RecordCollection};
use sc_holotable::locations::{Bodies, Placement, Transform};
use sc_holotable::surface::{Ecosystems, Surface};

type V = [f64; 3];

/// A place whose origin is farther from the ground (m) floats: it stands on
/// none.
const FLOATS: f64 = 1_000.0;
/// How many steps the piece of ground has from side to side.
const STEPS: usize = 192;

pub(crate) struct Ground {
    /// Of a point in the body's frame, how high the ground is there, from the
    /// body's middle (m).
    height: Box<dyn Fn(V) -> f64 + Send + Sync>,
    /// From the place's frame to the body's.
    out: Transform,
}

impl Ground {
    /// The ground under a placement; `None` for one in space or high above
    /// the ground, and where the game files have no terrain.
    pub fn read(
        assets: &AssetSource,
        bodies: &Bodies,
        place: &Placement,
    ) -> anyhow::Result<Option<Self>> {
        // What stands on a body is placed in the body's own file.
        let body = bodies.values().find(|b| b.container == place.socpak());
        let (Some(body), Some(position)) = (body, place.position()) else {
            return Ok(None);
        };
        let ecosystems = Ecosystems::build(assets).context("reading the ecosystems")?;
        let surface = Surface::read(assets, &ecosystems, body)
            .with_context(|| format!("reading the ground of {}", body.short_id()))?;
        let Some(surface) = surface else {
            return Ok(None);
        };
        let turn = place.rotation().unwrap_or([1.0, 0.0, 0.0, 0.0]);
        let ground = Self {
            height: Box::new(move |p| surface.radius() + surface.height(p)),
            out: frame(position, turn),
        };
        Ok((ground.over([0.0; 3]).abs() < FLOATS).then_some(ground))
    }

    /// How high a point of the place's frame is over the ground; below zero
    /// it is buried.
    pub fn over(&self, p: V) -> f64 {
        let p = put(&self.out, p);
        dot(p, p).sqrt() - (self.height)(p)
    }

    /// A round piece of ground: corners and triangles, in the place's frame.
    pub fn piece(&self, middle: [f64; 2], reach: f64) -> (Vec<[f32; 3]>, Vec<u32>) {
        let step = 2.0 * reach / STEPS as f64;
        let mut number = vec![u32::MAX; (STEPS + 1) * (STEPS + 1)];
        let (mut corners, mut triangles) = (vec![], vec![]);
        for y in 0..=STEPS {
            for x in 0..=STEPS {
                let off = [x, y].map(|k| k as f64 * step - reach);
                if off[0].hypot(off[1]) > reach {
                    continue;
                }
                let flat = [middle[0] + off[0], middle[1] + off[1], 0.0];
                number[y * (STEPS + 1) + x] = corners.len() as u32;
                corners.push(self.under(flat).map(|v| v as f32));
            }
        }
        for y in 0..STEPS {
            for x in 0..STEPS {
                let at = |dx: usize, dy: usize| number[(y + dy) * (STEPS + 1) + x + dx];
                let quad = [at(0, 0), at(1, 0), at(1, 1), at(0, 1)];
                if quad.iter().all(|&i| i != u32::MAX) {
                    triangles.extend([0, 1, 2, 0, 2, 3].map(|i| quad[i]));
                }
            }
        }
        (corners, triangles)
    }

    /// The ground straight above or below a point of the place's frame.
    pub fn under(&self, p: V) -> V {
        let q = put(&self.out, p);
        let k = (self.height)(q) / dot(q, q).sqrt();
        let off: V = std::array::from_fn(|i| q[i] * k - self.out[i][3]);
        // The frame only turns, so its inverse is its transpose.
        std::array::from_fn(|j| (0..3).map(|i| self.out[i][j] * off[i]).sum())
    }

    /// Flat ground at `height` over the place's origin, on a body of this
    /// radius.
    #[cfg(test)]
    pub fn flat(radius: f64, height: f64) -> Self {
        Self {
            height: Box::new(move |_| radius + height),
            out: frame([0.0, 0.0, radius], [1.0, 0.0, 0.0, 0.0]),
        }
    }
}

/// `turn` is a quaternion, w first.
fn frame(at: V, [w, x, y, z]: [f64; 4]) -> Transform {
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
            at[0],
        ],
        [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
            at[1],
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
            at[2],
        ],
    ]
}

fn put(m: &Transform, p: V) -> V {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_measured_from_the_place() {
        let ground = Ground::flat(300_000.0, -12.0);
        assert!((ground.over([0.0, 0.0, 0.0]) - 12.0).abs() < 1e-6);
        assert!((ground.over([5.0, 0.0, -20.0]) + 8.0).abs() < 1e-3);
        assert!((ground.under([5.0, 7.0, 90.0])[2] + 12.0).abs() < 1e-3);
    }

    #[test]
    fn a_turned_place_sees_the_same_ground() {
        // On the equator, up is the body's +X: a quarter turn about Y.
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let ground = Ground {
            height: Box::new(|_| 1_000_030.0),
            out: frame([1_000_000.0, 0.0, 0.0], [half, 0.0, half, 0.0]),
        };
        assert!((ground.over([0.0, 0.0, 40.0]) - 10.0).abs() < 1e-6);
        let under = ground.under([100.0, -50.0, 0.0]);
        for (got, want) in under.iter().zip([100.0, -50.0, 30.0]) {
            assert!((got - want).abs() < 0.02, "{under:?}");
        }
    }

    #[test]
    fn the_piece_is_round_and_bends_with_the_body() {
        let (corners, triangles) = Ground::flat(300_000.0, 0.0).piece([40.0, 0.0], 1_000.0);
        assert!(triangles.iter().all(|&i| (i as usize) < corners.len()));
        let far = |c: &[f32; 3]| (c[0] - 40.0).hypot(c[1]);
        assert!(corners.iter().all(|c| far(c) < 1_000.5));
        assert!(corners.iter().map(far).fold(0.0, f32::max) > 985.0);
        let low = corners.iter().map(|c| c[2]).fold(f32::MAX, f32::min);
        assert!((-1.9..-1.4).contains(&low), "{low}");
    }
}
