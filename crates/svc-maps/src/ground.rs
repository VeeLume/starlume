//! The ground of a planet or moon: read once ([`Terrain`]), then asked as often
//! as one likes. The globe is made from it (`relief`), the ground one zooms in
//! on ([`Land`]), and what a place's buildings stand on ([`Ground`]).

use std::sync::Arc;

use anyhow::Context;
use rayon::prelude::*;
use sc_holotable::asset::AssetSource;
use sc_holotable::locations::{Body, Transform};
use sc_holotable::surface::{Ecosystems, Surface};

use crate::outside::Stands;
use crate::relief::{Relief, relief};

type V = [f64; 3];
/// Red, green and blue of the ground as the game has it (sRGB), and how much
/// of the sea lies over it: 0 is dry land, 255 deep water.
pub(crate) type Tint = [u8; 4];

/// A place whose origin is farther from the ground (m) floats: it stands on
/// none.
const FLOATS: f64 = 1_000.0;
/// How many steps the piece of ground has from side to side.
const STEPS: usize = 192;

/// Heights along a side of a [`Land`]'s square, and colours.
const SIDE: usize = 512;
const TINTS: usize = 256;
/// How far the widest square reaches, in radii of the body: past what one
/// sees of it from low above the ground.
const WIDEST: f64 = 0.4;
/// The game's map of the ground's colours has cells of a few metres: over so
/// many each way they run into each other.
const SOFT: f64 = 4.0;
/// The finest square reaches no farther than this (m): a height a metre.
const FINEST: f64 = 256.0;
/// Water at the shore, and from how deep (m) on it is as dark as it gets.
const SHALLOW: f64 = 110.0;
const DEEP: f64 = 400.0;

/// The ground of one planet or moon. It holds the body's maps, up to 160 MB:
/// for as long as one looks at that body.
pub struct Terrain {
    surface: Surface,
}

impl Terrain {
    /// `None` for a body without ground, like a gas giant or ArcCorp.
    /// Blocking for a second or two.
    pub fn read(assets: &AssetSource, body: &Body) -> anyhow::Result<Option<Self>> {
        let ecosystems = Ecosystems::build(assets).context("reading the ecosystems")?;
        let surface = Surface::read_with_ground_types(assets, &ecosystems, body)
            .with_context(|| format!("reading the ground of {}", body.short_id()))?;
        Ok(surface.map(|surface| Self { surface }))
    }

    /// How high the ground is, or the sea over it, m from the radius.
    pub fn height(&self, p: V) -> f64 {
        let ground = self.surface.height(p);
        (self.surface.sea()).map_or(ground, |sea| ground.max(sea.height))
    }

    /// `None` where the game's rule for the colours is not known (Nyx I).
    fn tint(&self, p: V) -> Option<Tint> {
        let [r, g, b] = self.surface.ground_type(p)?.color;
        let deep = (self.surface.sea()).map_or(0.0, |sea| sea.height - self.surface.height(p));
        Some([r, g, b, water(deep)])
    }

    fn frozen(&self) -> bool {
        self.surface.sea().is_some_and(|sea| sea.frozen)
    }

    /// All around the body, for its globe. Blocking for some seconds, on half
    /// the processor's cores: the game may be running.
    pub fn relief(&self) -> anyhow::Result<Relief> {
        let radius = self.surface.radius();
        crate::on_half_the_cores(|| Relief {
            frozen: self.frozen(),
            ..relief(radius, |p| self.height(p), |p| self.tint(p))
        })
    }

    /// The ground around the point straight above or below `at` (m, in the
    /// body's frame). Blocking for a part of a second.
    pub fn land(&self, at: V) -> anyhow::Result<Land> {
        let radius = self.surface.radius();
        crate::on_half_the_cores(|| Land {
            frozen: self.frozen(),
            ..land(radius, at, |p| self.height(p), |p| self.tint(p))
        })
    }
}

/// How much of the sea shows that many metres over its floor.
fn water(deep: f64) -> u8 {
    if deep <= 0.0 {
        return 0;
    }
    (SHALLOW + (255.0 - SHALLOW) * (deep / DEEP).min(1.0).sqrt()) as u8
}

/// The mean of some points' colours. A point under water next to a dry one
/// makes a shore, half of each.
pub(crate) fn mean(tints: impl Iterator<Item = Option<Tint>>) -> Option<Tint> {
    let (mut sum, mut n) = ([0u32; 4], 0);
    for tint in tints {
        let tint = tint?;
        (0..4).for_each(|i| sum[i] += u32::from(tint[i]));
        n += 1;
    }
    (n > 0).then(|| sum.map(|s| (s / n) as u8))
}

/// The ground around a point, for zooming in on it: squares of heights with
/// the point in the middle, each half as wide as the one before and so twice
/// as fine, and the same of colours.
///
/// A height at `(x, y)` is of the ground straight above or below that point
/// of the flat plane there, seen from the body's middle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Land {
    /// The point, on the ground, m from the body's middle in the body's
    /// frame.
    pub at: V,
    /// Its east, north and up as the columns, row by row.
    pub turn: [V; 3],
    /// The body's radius, m.
    pub radius: f64,
    /// From the middle of the first square to its edge, m.
    pub reach: f64,
    pub side: u32,
    /// Colours along a side; 0 where the game's are not known.
    pub tinted: u32,
    /// Its sea is ice.
    pub frozen: bool,
    /// Of every square what 0 and 65535 stand for, m over the point's own
    /// distance from the body's middle.
    pub spans: Vec<[f32; 2]>,
    /// The squares one after the other, each row by row from its lowest `x`
    /// and `y`: numbers of 16 bits, low byte first.
    pub heights: Vec<u8>,
    /// The same way: red, green, blue, water.
    pub tints: Vec<u8>,
}

impl Land {
    /// All of it as bytes, for the page: `side`, the number of squares,
    /// `tinted` and `frozen` as whole numbers of 32 bits; `at`, `turn`,
    /// `radius` and `reach` as floats of 64; `spans` as floats of 32; then
    /// the heights and the colours.
    pub fn packed(&self) -> Vec<u8> {
        let size = 128 + self.spans.len() * 8 + self.heights.len() + self.tints.len();
        let mut out = Vec::with_capacity(size);
        let squares = self.spans.len() as u32;
        let head = [self.side, squares, self.tinted, u32::from(self.frozen)];
        out.extend(head.iter().flat_map(|n| n.to_le_bytes()));
        let lengths = (self.at.iter()).chain(self.turn.iter().flatten());
        for m in lengths.chain([&self.radius, &self.reach]) {
            out.extend(m.to_le_bytes());
        }
        out.extend(self.spans.iter().flatten().flat_map(|m| m.to_le_bytes()));
        out.extend(&self.heights);
        out.extend(&self.tints);
        out
    }
}

/// A square of colours, each as the usual one of those up to `r` away, twice:
/// it runs evenly then.
fn soften(mut tints: Vec<Tint>, side: usize, r: usize) -> Vec<Tint> {
    if r == 0 {
        return tints;
    }
    // Along the rows and, turned over, along the columns; twice.
    for _ in 0..4 {
        let from = tints.clone();
        for (y, row) in from.chunks_exact(side).enumerate() {
            for x in 0..side {
                let near = &row[x.saturating_sub(r)..(x + r + 1).min(side)];
                let n = near.len() as u32;
                tints[x * side + y] = std::array::from_fn(|c| {
                    ((near.iter().map(|t| u32::from(t[c])).sum::<u32>() + n / 2) / n) as u8
                });
            }
        }
    }
    tints
}

/// East, north and up at a point of a body, as the columns; east of a pole is
/// +y.
fn compass(at: V) -> [V; 3] {
    let far = dot(at, at).sqrt();
    let up = at.map(|x| x / far);
    let flat = up[0].hypot(up[1]);
    let east = if flat < 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        [-up[1] / flat, up[0] / flat, 0.0]
    };
    let north = [
        up[1] * east[2] - up[2] * east[1],
        up[2] * east[0] - up[0] * east[2],
        up[0] * east[1] - up[1] * east[0],
    ];
    std::array::from_fn(|i| [east[i], north[i], up[i]])
}

fn land(
    radius: f64,
    at: V,
    top: impl Fn(V) -> f64 + Sync,
    tint: impl Fn(V) -> Option<Tint> + Sync,
) -> Land {
    let turn = compass(at);
    let base = radius + top(at);
    let at = turn.map(|row| row[2] * base);
    let out: Transform = std::array::from_fn(|i| [turn[i][0], turn[i][1], turn[i][2], at[i]]);
    let widest = radius * WIDEST;
    let squares = (widest / FINEST).log2().ceil().max(0.0) as usize + 1;
    let known = tint(at).is_some();
    let (mut spans, mut heights, mut tints) = (vec![], vec![], vec![]);
    for k in 0..squares {
        let reach = widest / f64::from(1u32 << k);
        let along = |at: f64, side: usize| (at / side as f64 * 2.0 - 1.0) * reach;
        let metres: Vec<f64> = (0..SIDE * SIDE)
            .into_par_iter()
            .map(|i| {
                let [x, y] = [i % SIDE, i / SIDE].map(|n| along(n as f64 + 0.5, SIDE));
                radius + top(put(&out, [x, y, 0.0])) - base
            })
            .collect();
        let (low, high) =
            (metres.iter()).fold((f64::MAX, f64::MIN), |(l, h), &m| (l.min(m), h.max(m)));
        let span = (high - low).max(1e-3);
        spans.push([low as f32, (low + span) as f32]);
        heights.extend(
            (metres.iter()).flat_map(|m| {
                (((m - low) / span * f64::from(u16::MAX)).round() as u16).to_le_bytes()
            }),
        );
        if !known {
            continue;
        }
        let colours: Vec<Tint> = (0..TINTS * TINTS)
            .into_par_iter()
            .map(|i| {
                let four = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
                mean(four.into_iter().map(|(dx, dy)| {
                    let x = along((i % TINTS) as f64 + dx, TINTS);
                    let y = along((i / TINTS) as f64 + dy, TINTS);
                    tint(put(&out, [x, y, 0.0]))
                }))
                .unwrap_or_default()
            })
            .collect();
        let soft = (SOFT / (reach * 2.0 / TINTS as f64)).round() as usize;
        tints.extend(soften(colours, TINTS, soft).into_iter().flatten());
    }
    Land {
        at,
        turn,
        radius,
        reach: widest,
        side: SIDE as u32,
        tinted: if known { TINTS as u32 } else { 0 },
        frozen: false,
        spans,
        heights,
        tints,
    }
}

/// The ground under one place, in the place's own frame.
pub(crate) struct Ground {
    /// Of a point in the body's frame, how high the ground is there, from the
    /// body's middle (m).
    height: Box<dyn Fn(V) -> f64 + Send + Sync>,
    /// From the place's frame to the body's.
    out: Transform,
}

impl Ground {
    /// `None` for a place high above the ground.
    pub fn under_place(terrain: &Arc<Terrain>, at: V, turn: [f64; 4]) -> Option<Self> {
        let terrain = Arc::clone(terrain);
        let ground = Self {
            height: Box::new(move |p| terrain.surface.radius() + terrain.surface.height(p)),
            out: frame(at, turn),
        };
        (ground.over([0.0; 3]).abs() < FLOATS).then_some(ground)
    }

    /// Where the place is on its body.
    pub fn stands(&self) -> Stands {
        Stands {
            at: std::array::from_fn(|i| self.out[i][3]),
            turn: std::array::from_fn(|i| std::array::from_fn(|j| self.out[i][j])),
        }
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

    /// Ground that rises to the north, around a point on the equator, with a
    /// sea to the west: each square has it at its own scale.
    #[test]
    fn the_squares_lie_as_the_compass_does() {
        let radius = 300_000.0;
        let rise = |p: V| 0.1 * p[2] / p[0] * radius;
        let tint = |p: V| Some([10, 20, 30, water(-p[1])]);
        let land = land(radius, [500.0, 0.0, 0.0], rise, tint);
        assert_eq!(land.at, [radius, 0.0, 0.0]);
        assert_eq!(
            land.turn,
            [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(land.spans.len(), 10);
        assert_eq!(land.heights.len(), 10 * SIDE * SIDE * 2);
        assert_eq!(land.tints.len(), 10 * TINTS * TINTS * 4);
        let all = 128 + 10 * 8 + land.heights.len() + land.tints.len();
        assert_eq!(land.packed().len(), all);
        for k in 0..10 {
            let reach = land.reach / f64::from(1u32 << k);
            let want = 0.1 * reach * (1.0 - 1.0 / SIDE as f64);
            for x in [0, SIDE - 1] {
                let i = (((k + 1) * SIDE - 1) * SIDE + x) * 2;
                let step = u16::from_le_bytes([land.heights[i], land.heights[i + 1]]);
                let [low, high] = land.spans[k];
                let got = f64::from(low + f32::from(step) / 65535.0 * (high - low));
                assert!(
                    (got - want).abs() < 0.01 + reach * 1e-5,
                    "{k}: {got} {want}"
                );
            }
            let row = &land.tints[k * TINTS * TINTS * 4..][..TINTS * 4];
            assert_eq!(row[..3], [10, 20, 30]);
            assert!(row[3] > 100, "water in the west");
            assert_eq!(row[TINTS * 4 - 1], 0, "none in the east");
        }
    }

    #[test]
    fn hard_edges_between_colours_run_into_each_other() {
        let side = 16;
        let half = |i: usize| {
            if i % side < 8 {
                [0; 4]
            } else {
                [200, 100, 50, 0]
            }
        };
        let sharp: Vec<Tint> = (0..side * side).map(half).collect();
        assert_eq!(soften(sharp.clone(), side, 0), sharp);
        let soft = soften(sharp, side, 2);
        let row: Vec<u8> = soft[..side].iter().map(|t| t[0]).collect();
        assert_eq!((row[0], row[15]), (0, 200));
        assert!(row.is_sorted() && row[7] > 60 && row[8] < 140, "{row:?}");
        // Along the edge nothing changes.
        assert_eq!(soft[5 * side..6 * side], soft[..side]);
    }

    #[test]
    fn a_body_without_known_colours_has_none() {
        let land = land(300_000.0, [0.0, 0.0, -1.0], |_| 0.0, |_| None);
        assert_eq!((land.tinted, land.tints.len()), (0, 0));
        assert_eq!(land.at, [0.0, 0.0, -300_000.0]);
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
