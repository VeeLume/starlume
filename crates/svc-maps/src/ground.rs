//! The ground of a planet or moon: read once ([`Terrain`]), then asked as often
//! as one likes. The globe is made from it (`relief`), the ground one zooms in
//! on ([`Land`]), and what a place's buildings stand on ([`Ground`]).

use std::sync::Arc;

use anyhow::Context;
use rayon::prelude::*;
use sc_holotable::asset::AssetSource;
use sc_holotable::locations::{Body, Transform};
use sc_holotable::surface::{Ecosystems, GroundBox, Surface};

use crate::outside::Stands;
use crate::relief::{Relief, relief};

type V = [f64; 3];
/// Red, green and blue of the ground as the game has it (sRGB), and how much
/// of the sea lies over it: 0 is dry land, 255 deep water.
pub(crate) type Tint = [u8; 4];

/// A place whose origin is farther from the ground (m) floats: it stands on
/// none.
const FLOATS: f64 = 1_000.0;
/// Steps of the piece of ground (m), so that it has the edges of what places
/// level; and how many at least and at most it has from side to side.
const STEP: f64 = 3.0;
const STEPS: (f64, f64) = (192.0, 800.0);
/// The same where there is a hole in it.
const FINE: f64 = 0.5;
/// A hole farther from a place (m) is not its own.
const ITS_OWN: f64 = 5_000.0;

/// Heights along a side of a [`Land`]'s square, and colours.
const SIDE: usize = 512;
const TINTS: usize = 256;
/// How far the widest square reaches, in radii of the body: past what one
/// sees of it from low above the ground.
const WIDEST: f64 = 0.4;
/// The finest square reaches no farther than this (m): a height a metre.
const FINEST: f64 = 256.0;
/// How steep the ground is counts over so much of it (m).
const FOOT: f64 = 2.0;
/// Colours no farther apart than this (m) are one point's each.
const PLAIN: f64 = 8.0;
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

    /// How high the ground is, or the sea over it, m from the radius: levelled
    /// where places do that.
    pub fn height(&self, p: V) -> f64 {
        let ground = self.surface.height(p);
        (self.surface.sea()).map_or(ground, |sea| ground.max(sea.height))
    }

    /// `None` where the game's rule for the colours is not known (Nyx I).
    /// `rock`: steep ground is bare, for three more heights a point.
    fn tint(&self, p: V, rock: bool) -> Option<Tint> {
        let ground = self.surface.ground_type(p)?;
        let from = ground.rock_from.filter(|_| rock);
        let [r, g, b] = if from.is_some_and(|from| self.steep(p) >= from) {
            ground.rock_color
        } else {
            ground.color
        };
        let deep = (self.surface.sea()).map_or(0.0, |sea| sea.height - self.surface.height(p));
        Some([r, g, b, water(deep)])
    }

    /// How steep the ground is there: 1 minus the cosine of its angle.
    fn steep(&self, p: V) -> f64 {
        let turn = compass(p);
        let foot = FOOT / self.surface.radius();
        let far = dot(p, p).sqrt();
        let to = |k: usize| {
            self.surface
                .height(std::array::from_fn(|i| p[i] / far + turn[i][k] * foot))
        };
        let here = self.surface.height(p);
        let rise = (to(0) - here).hypot(to(1) - here) / FOOT;
        1.0 - 1.0 / rise.hypot(1.0)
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
            // Rock is too little of a whole body to change its colours.
            ..relief(radius, |p| self.height(p), |p| self.tint(p, false))
        })
    }

    /// The ground around the point straight above or below `at` (m, in the
    /// body's frame). Blocking for a part of a second.
    pub fn land(&self, at: V) -> anyhow::Result<Land> {
        let radius = self.surface.radius();
        crate::on_half_the_cores(|| Land {
            frozen: self.frozen(),
            ..land(radius, at, |p| self.height(p), |p| self.tint(p, true))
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
    (n > 0).then(|| sum.map(|s| ((s + n / 2) / n) as u8))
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
    let (mut spans, mut heights) = (vec![], vec![]);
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
    }
    // From the finest out: what lies in the middle of a square is the finer
    // one's already.
    let mut colours: Vec<Vec<Tint>> = vec![];
    for k in (0..if known { squares } else { 0 }).rev() {
        let texel = widest / f64::from(1u32 << k) * 2.0 / TINTS as f64;
        let spots: &[(f64, f64)] = if texel <= PLAIN {
            &[(0.5, 0.5)]
        } else {
            &[(0.25, 0.25), (0.75, 0.75)]
        };
        let finer = colours.last();
        let square = (0..TINTS * TINTS).into_par_iter().map(|i| {
            let (x, y) = (i % TINTS, i / TINTS);
            let inner = TINTS / 4..TINTS * 3 / 4;
            if let Some(finer) = finer.filter(|_| inner.contains(&x) && inner.contains(&y)) {
                let of = |n: usize| {
                    let (x, y) = ((x - inner.start) * 2 + n % 2, (y - inner.start) * 2 + n / 2);
                    Some(finer[y * TINTS + x])
                };
                return mean((0..4).map(of)).unwrap_or_default();
            }
            let along = |n: usize, d: f64| (n as f64 + d - TINTS as f64 / 2.0) * texel;
            let at = |&(dx, dy): &(f64, f64)| tint(put(&out, [along(x, dx), along(y, dy), 0.0]));
            mean(spots.iter().map(at)).unwrap_or_default()
        });
        colours.push(square.collect());
    }
    let tints = (colours.iter().rev().flatten().flatten().copied()).collect();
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

/// From a place's frame into a box of its ground, whose sides are at -1 and 1.
pub(crate) type Hole = Transform;

/// The ground under one place, in the place's own frame.
pub(crate) struct Ground {
    /// Of a point in the body's frame, how high the ground is there, from the
    /// body's middle (m).
    height: Box<dyn Fn(V) -> f64 + Send + Sync>,
    /// From the place's frame to the body's.
    out: Transform,
    /// Where it is open, for what lies below.
    pub holes: Vec<Hole>,
}

impl Ground {
    /// `None` for a place high above the ground.
    pub fn under_place(terrain: &Arc<Terrain>, at: V, turn: [f64; 4]) -> Option<Self> {
        let out = frame(at, turn);
        let near = |b: &&GroundBox| {
            let off: V = std::array::from_fn(|i| b.center[i] - at[i]);
            dot(off, off) < ITS_OWN * ITS_OWN
        };
        let holes = terrain.surface.holes().filter(near);
        let holes = holes.map(|b| hole(b, &out)).collect();
        let terrain = Arc::clone(terrain);
        let ground = Self {
            height: Box::new(move |p| terrain.surface.radius() + terrain.surface.height(p)),
            out,
            holes,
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

    /// Whether a point is in a hole.
    pub fn open(&self, p: V) -> bool {
        let inside = |h: &Hole| put(h, p).iter().all(|c| c.abs() <= 1.0);
        self.holes.iter().any(inside)
    }

    /// A round piece of ground without its holes: corners and triangles, in
    /// the place's frame.
    pub fn piece(&self, middle: [f64; 2], reach: f64) -> (Vec<[f32; 3]>, Vec<u32>) {
        let steps = (2.0 * reach / STEP).ceil().clamp(STEPS.0, STEPS.1);
        let step = 2.0 * reach / steps;
        let wide = steps as usize + 1;
        let spot = |x: f64, y: f64| [x * step - reach, y * step - reach];
        let under = |[x, y]: [f64; 2]| self.under([middle[0] + x, middle[1] + y, 0.0]);
        let whole: Vec<Option<V>> = (0..wide * wide)
            .into_par_iter()
            .map(|i| {
                let off = spot((i % wide) as f64, (i / wide) as f64);
                (off[0].hypot(off[1]) <= reach).then(|| under(off))
            })
            .collect();
        let mut number = vec![u32::MAX; whole.len()];
        let (mut corners, mut triangles) = (vec![], vec![]);
        for (n, p) in number.iter_mut().zip(&whole) {
            if let Some(p) = p {
                *n = corners.len() as u32;
                corners.push(p.map(|v| v as f32));
            }
        }
        let parts = (step / FINE).ceil() as usize;
        for y in 0..wide - 1 {
            for x in 0..wide - 1 {
                let at = |dx: usize, dy: usize| (y + dy) * wide + x + dx;
                let quad = [at(0, 0), at(1, 0), at(1, 1), at(0, 1)];
                let Some(mid) = whole[quad[0]].filter(|_| quad.iter().all(|&i| whole[i].is_some()))
                else {
                    continue;
                };
                if !self.holes.iter().any(|h| touches(h, mid, step * 2.0)) {
                    triangles.extend([0, 1, 2, 0, 2, 3].map(|i| number[quad[i]]));
                    continue;
                }
                let part = |n: f64| n / parts as f64;
                for i in 0..parts * parts {
                    let (i, j) = ((i % parts) as f64, (i / parts) as f64);
                    let to = |dx, dy| under(spot(x as f64 + part(i + dx), y as f64 + part(j + dy)));
                    if self.open(to(0.5, 0.5)) {
                        continue;
                    }
                    let first = corners.len() as u32;
                    let four = [to(0.0, 0.0), to(1.0, 0.0), to(1.0, 1.0), to(0.0, 1.0)];
                    corners.extend(four.map(|p| p.map(|v| v as f32)));
                    triangles.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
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
            holes: vec![],
        }
    }
}

/// `out` is from the place's frame to the body's.
fn hole(b: &GroundBox, out: &Transform) -> Hole {
    std::array::from_fn(|i| {
        let along = |v: V| dot(b.axes[i], v) / b.half[i];
        std::array::from_fn(|j| {
            let column = [out[0][j], out[1][j], out[2][j]];
            along(if j < 3 {
                column
            } else {
                std::array::from_fn(|k| column[k] - b.center[k])
            })
        })
    })
}

/// Whether anything of a ball may be in it.
fn touches(h: &Hole, middle: V, r: f64) -> bool {
    let at = put(h, middle);
    (0..3).all(|i| at[i].abs() <= 1.0 + r * h[i][0].hypot(h[i][1]).hypot(h[i][2]))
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
            holes: vec![],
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
    fn a_body_without_known_colours_has_none() {
        let land = land(300_000.0, [0.0, 0.0, -1.0], |_| 0.0, |_| None);
        assert_eq!((land.tinted, land.tints.len()), (0, 0));
        assert_eq!(land.at, [0.0, 0.0, -300_000.0]);
    }

    #[test]
    fn a_hole_is_where_the_game_has_it() {
        let radius = 300_000.0;
        let mut ground = Ground::flat(radius, 0.0);
        // 20 by 8 m and turned a quarter about z, 100 m to the east.
        let b = GroundBox {
            center: [100.0, 0.0, radius + 2.0],
            axes: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            half: [10.0, 4.0, 6.0],
        };
        ground.holes = vec![hole(&b, &ground.out)];
        let open = |x, y, z| ground.open([x, y, z]);
        assert!(open(100.0, 9.0, 0.0) && open(97.0, 0.0, -3.0));
        assert!(!open(106.0, 0.0, 0.0) && !open(100.0, 0.0, -5.0));
        let (corners, triangles) = ground.piece([0.0, 0.0], 200.0);
        let flat = |t: &[u32]| {
            let [a, b, c] = [0, 1, 2].map(|i| corners[t[i] as usize].map(f64::from));
            (((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0).abs()
        };
        let size: f64 = triangles.chunks(3).map(flat).sum();
        let whole: f64 = {
            ground.holes.clear();
            let (corners, triangles) = ground.piece([0.0, 0.0], 200.0);
            let at = |i: u32| corners[i as usize].map(f64::from);
            (triangles.chunks(3))
                .map(|t| {
                    let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
                    (((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0).abs()
                })
                .sum()
        };
        assert!((whole - size - 160.0).abs() < 15.0, "{}", whole - size);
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
