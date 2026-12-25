//! Flat shapes in whole millimetres. Joining, cutting and growing is i_overlay's; the rest is distances.
//!
//! What comes from the game is rounded to the centimetre first, so that faces which nearly touch do touch.
use i_overlay::core::{
    fill_rule::FillRule,
    overlay::{Overlay, ShapeType},
    overlay_rule::OverlayRule,
};
use i_overlay::i_float::int::{angle::Angle, point::IntPoint};
use i_overlay::mesh::{
    int::{
        arc::ArcOptions,
        outline::offset::IntOutlineOffset,
        style::{IntLineJoin, IntOutlineStyle},
    },
    math::MathMode,
};
use rayon::prelude::*;
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Rectangle},
};

pub type Pt = IntPoint<i32>;
pub type Ring = Vec<Pt>;
pub type V2 = [f64; 2];
pub const MM: f64 = 1000.0;

/// metres to a point, rounded to the centimetre
pub fn pt(p: V2) -> Pt {
    Pt::new(
        (p[0] * 100.0).round() as i32 * 10,
        (p[1] * 100.0).round() as i32 * 10,
    )
}
pub fn m(p: Pt) -> V2 {
    [p.x as f64 / MM, p.y as f64 / MM]
}
pub fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn len(a: V2) -> f64 {
    a[0].hypot(a[1])
}
pub fn along(o: V2, u: V2, t: f64) -> V2 {
    [o[0] + u[0] * t, o[1] + u[1] * t]
}

fn twice(r: &[Pt]) -> i64 {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| a.x as i64 * b.y as i64 - b.x as i64 * a.y as i64)
        .sum()
}

/// Any number of shapes, each an outline (counter-clockwise) and its holes (clockwise). They do not overlap.
#[derive(Clone, Debug)]
pub struct Area {
    pub shapes: Vec<Vec<Ring>>,
    pub lo: [i32; 2],
    pub hi: [i32; 2],
    pub size: f64,
}

impl Default for Area {
    fn default() -> Self {
        Area {
            shapes: vec![],
            lo: [i32::MAX; 2],
            hi: [i32::MIN; 2],
            size: 0.0,
        }
    }
}

impl Area {
    fn of(mut shapes: Vec<Vec<Ring>>) -> Self {
        let mut a = Area::default();
        // crumbs of less than 2 cm2 are rounding
        shapes.retain(|s| {
            let t: i64 = s.iter().map(|r| twice(r)).sum();
            let keep = t > 400;
            if keep {
                a.size += t as f64 / 2e6
            }
            keep
        });
        for p in shapes.iter().filter_map(|s| s.first()).flatten() {
            a.lo = [a.lo[0].min(p.x), a.lo[1].min(p.y)];
            a.hi = [a.hi[0].max(p.x), a.hi[1].max(p.y)];
        }
        a.shapes = shapes;
        a
    }
    /// one simple outline, whichever way it runs
    pub fn ring(p: &[V2]) -> Self {
        let mut r: Ring = p.iter().map(|p| pt(*p)).collect();
        r.dedup();
        while r.len() > 1 && r[0] == r[r.len() - 1] {
            r.pop();
        }
        if twice(&r) < 0 {
            r.reverse()
        }
        Area::of(vec![vec![r]])
    }
    /// outlines laid over each other: what an odd number covers
    pub fn odd(rings: Vec<Ring>) -> Self {
        let mut o = Overlay::new(rings.iter().map(Vec::len).sum());
        o.add_source(&rings, ShapeType::Subject);
        Area::of(o.overlay(OverlayRule::Subject, FillRule::EvenOdd))
    }
    pub fn none(&self) -> bool {
        self.shapes.is_empty()
    }
    pub fn rings(&self) -> impl Iterator<Item = &Ring> {
        self.shapes.iter().flatten()
    }
    pub fn corners(&self) -> usize {
        self.rings().map(Vec::len).sum()
    }
    pub fn points(&self) -> impl Iterator<Item = V2> + '_ {
        self.rings().flatten().map(|p| m(*p))
    }
    pub fn edges(&self) -> impl Iterator<Item = (V2, V2)> + '_ {
        self.rings().flat_map(|r| {
            r.iter()
                .zip(r.iter().cycle().skip(1))
                .map(|(a, b)| (m(*a), m(*b)))
        })
    }
    /// its separate shapes, those larger than `least`
    pub fn parts(self, least: f64) -> Vec<Area> {
        self.shapes
            .into_iter()
            .map(|s| Area::of(vec![s]))
            .filter(|a| a.size > least)
            .collect()
    }
    /// without holes smaller than `least`
    pub fn filled(&self, least: f64) -> Area {
        let s: Vec<Area> = self
            .shapes
            .iter()
            .map(|s| {
                Area::of(vec![
                    s.iter()
                        .enumerate()
                        .filter(|(i, r)| *i == 0 || -twice(r) as f64 / 2e6 > least)
                        .map(|(_, r)| r.clone())
                        .collect(),
                ])
            })
            .collect();
        join(&s)
    }
    pub fn centre(&self) -> V2 {
        let (mut x, mut y, mut t) = (0.0, 0.0, 0.0);
        for (a, b) in self.edges() {
            let c = a[0] * b[1] - b[0] * a[1];
            x += (a[0] + b[0]) * c;
            y += (a[1] + b[1]) * c;
            t += c
        }
        [x / t / 3.0, y / t / 3.0]
    }
    pub fn holds(&self, p: V2) -> bool {
        let (x, y) = (p[0] * MM, p[1] * MM);
        if x < self.lo[0] as f64
            || x > self.hi[0] as f64
            || y < self.lo[1] as f64
            || y > self.hi[1] as f64
        {
            return false;
        }
        let mut odd = false;
        for r in self.rings() {
            let mut a = r[r.len() - 1];
            for &b in r {
                if (a.y as f64 > y) != (b.y as f64 > y)
                    && x < a.x as f64 + (y - a.y as f64) * (b.x - a.x) as f64 / (b.y - a.y) as f64
                {
                    odd = !odd
                }
                a = b;
            }
        }
        odd
    }
    /// metres from a point, 0 inside
    pub fn from(&self, p: V2) -> f64 {
        if self.holds(p) {
            return 0.0;
        }
        self.edges()
            .map(|(a, b)| to_edge(p, a, b).0)
            .fold(f64::MAX, f64::min)
    }
    fn apart(&self, b: &Area, d: f64) -> bool {
        let d = (d * MM) as i64 + 1;
        (0..2).any(|k| {
            self.lo[k] as i64 > b.hi[k] as i64 + d || b.lo[k] as i64 > self.hi[k] as i64 + d
        })
    }
    /// the shortest way to another area, when that is no longer than `d` metres
    pub fn to(&self, b: &Area, d: f64) -> Option<(f64, V2, V2)> {
        if self.none() || b.none() || self.apart(b, d) {
            return None;
        }
        // one of the smaller one's corners lies in the other, or their edges are near
        let near = |a: &Area, b: &Area| -> Vec<(V2, V2)> {
            let (lo, hi) = (
                [b.lo[0] as f64 / MM - d, b.lo[1] as f64 / MM - d],
                [b.hi[0] as f64 / MM + d, b.hi[1] as f64 / MM + d],
            );
            a.edges()
                .filter(|(p, q)| (0..2).all(|k| p[k].min(q[k]) <= hi[k] && p[k].max(q[k]) >= lo[k]))
                .collect()
        };
        for (a, b) in [(self, b), (b, self)] {
            for s in &a.shapes {
                let p = m(s[0][0]);
                if b.holds(p) {
                    return Some((0.0, p, p));
                }
            }
        }
        let (a, mut c) = (near(self, b), near(b, self));
        c.sort_by(|p, q| p.0[0].min(p.1[0]).total_cmp(&q.0[0].min(q.1[0])));
        let wide = c
            .iter()
            .map(|e| (e.0[0] - e.1[0]).abs())
            .fold(0.0, f64::max);
        let mut best = (d, [0.0; 2], [0.0; 2]);
        let mut found = false;
        for (p, q) in a {
            let (x0, x1, y0, y1) = (
                p[0].min(q[0]),
                p[0].max(q[0]),
                p[1].min(q[1]),
                p[1].max(q[1]),
            );
            let from = c.partition_point(|e| e.0[0].min(e.1[0]) < x0 - best.0 - wide);
            for (r, s) in &c[from..] {
                if r[0].min(s[0]) > x1 + best.0 {
                    break;
                }
                if r[0].max(s[0]) < x0 - best.0
                    || r[1].min(s[1]) > y1 + best.0
                    || r[1].max(s[1]) < y0 - best.0
                {
                    continue;
                }
                let w = edges(p, q, *r, *s);
                if w.0 <= best.0 {
                    best = w;
                    found = true;
                    if w.0 == 0.0 {
                        return Some(best);
                    }
                }
            }
        }
        found.then_some(best)
    }
    pub fn near(&self, b: &Area, d: f64) -> bool {
        self.to(b, d).is_some()
    }
    /// grown by `d` metres (shrunk below 0), with corners of eight sides to a circle or sharp ones up to twice as far
    pub fn grow(&self, d: f64, sharp: bool) -> Area {
        if self.none() {
            return Area::default();
        }
        let turn = |deg: f64| Angle::from_bits((deg / 360.0 * 4294967296.0) as u32);
        let how = if sharp {
            IntLineJoin::Miter(turn(60.0))
        } else {
            IntLineJoin::Round(ArcOptions {
                max_step: turn(45.0),
                ..Default::default()
            })
        };
        Area::of(
            self.shapes
                .outline(
                    &IntOutlineStyle::new((d * MM).round() as i32)
                        .line_join(how)
                        .math(MathMode::Float),
                )
                .unwrap_or_default(),
        )
    }
    /// fewer corners: those less than `d` metres beside the line between their neighbours go
    pub fn simple(&self, d: f64) -> Area {
        let s: Vec<Vec<Ring>> = self
            .shapes
            .iter()
            .map(|s| {
                s.iter()
                    .map(|r| thin(r, d * MM))
                    .filter(|r| r.len() > 2)
                    .collect::<Vec<_>>()
            })
            .filter(|s: &Vec<Ring>| !s.is_empty())
            .collect();
        let mut o = Overlay::new(self.corners());
        o.add_source(&s, ShapeType::Subject);
        Area::of(o.overlay(OverlayRule::Subject, FillRule::NonZero))
    }
    pub fn hull(&self) -> Area {
        hull(self.points())
    }
    /// the smallest rectangle around it: its corners, its short and its long side
    pub fn frame(&self) -> Option<([V2; 4], f64, f64)> {
        let h = self.hull();
        let mut best: Option<([V2; 4], f64, f64)> = None;
        for (a, b) in h.edges() {
            let l = len(sub(b, a));
            if l == 0.0 {
                continue;
            }
            let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let v = [-u[1], u[0]];
            let (mut x, mut y) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
            for p in h.points() {
                let (s, t) = (dot(p, u), dot(p, v));
                x = (x.0.min(s), x.1.max(s));
                y = (y.0.min(t), y.1.max(t))
            }
            let (w, d) = (x.1 - x.0, y.1 - y.0);
            if best.as_ref().is_none_or(|b| w * d < b.1 * b.2) {
                let at = |s: f64, t: f64| [u[0] * s + v[0] * t, u[1] * s + v[1] * t];
                best = Some((
                    [at(x.0, y.0), at(x.1, y.0), at(x.1, y.1), at(x.0, y.1)],
                    w.min(d),
                    w.max(d),
                ));
            }
        }
        best
    }
    /// the parts of a line outside of all `walls`
    pub fn open(a: V2, b: V2, walls: &[&Area]) -> Vec<(V2, V2)> {
        let mut t = vec![0.0, 1.0];
        for (p, q) in walls.iter().flat_map(|w| w.edges()) {
            if let Some(x) = cross(a, b, p, q) {
                t.push(x)
            }
        }
        t.sort_by(f64::total_cmp);
        let at = |t: f64| along(a, sub(b, a), t);
        let mut out: Vec<(V2, V2)> = vec![];
        for w in t.windows(2) {
            if w[1] - w[0] < 1e-9 || walls.iter().any(|x| x.holds(at((w[0] + w[1]) / 2.0))) {
                continue;
            }
            match out.last_mut() {
                Some(l) if l.1 == at(w[0]) => l.1 = at(w[1]),
                _ => out.push((at(w[0]), at(w[1]))),
            }
        }
        out
    }
    /// the middle of the largest circle that fits, to half a metre
    pub fn widest(&self) -> V2 {
        let deep = |p: V2| {
            let d = self
                .edges()
                .map(|(a, b)| to_edge(p, a, b).0)
                .fold(f64::MAX, f64::min);
            if self.holds(p) { d } else { -d }
        };
        let (lo, hi) = (
            m(Pt::new(self.lo[0], self.lo[1])),
            m(Pt::new(self.hi[0], self.hi[1])),
        );
        let mut h = ((hi[0] - lo[0]).min(hi[1] - lo[1]) / 2.0).max(0.5);
        let mut cells = vec![];
        let (nx, ny) = (
            ((hi[0] - lo[0]) / h / 2.0).ceil() as i32,
            ((hi[1] - lo[1]) / h / 2.0).ceil() as i32,
        );
        for i in 0..nx.max(1) {
            for j in 0..ny.max(1) {
                cells.push([
                    lo[0] + h * (2 * i + 1) as f64,
                    lo[1] + h * (2 * j + 1) as f64,
                ])
            }
        }
        let mut best = (f64::MIN, self.centre());
        loop {
            let d: Vec<f64> = cells.iter().map(|c| deep(*c)).collect();
            for (c, d) in cells.iter().zip(&d) {
                if *d > best.0 {
                    best = (*d, *c)
                }
            }
            if h < 0.25 {
                return best.1;
            }
            let left: Vec<V2> = cells
                .iter()
                .zip(&d)
                .filter(|(_, d)| **d + h * 1.4143 > best.0 + 0.25)
                .map(|(c, _)| *c)
                .collect();
            h /= 2.0;
            cells = left
                .iter()
                .flat_map(|c| {
                    [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].map(|s| along(*c, s, h))
                })
                .collect();
        }
    }
}

/// A large area in squares of 40 m: one long outline is slow to ask with.
pub struct Tiles {
    pub parts: Vec<Area>,
    tree: Tree,
}
impl Tiles {
    pub fn new(a: &Area) -> Self {
        const W: i32 = 40_000;
        let mut parts = a.clone().parts(0.0);
        // first by columns, then each column by rows
        for k in 0..2 {
            parts = parts
                .into_par_iter()
                .flat_map_iter(|p| {
                    let (from, to) = (p.lo[k].div_euclid(W), p.hi[k].div_euclid(W));
                    if from == to {
                        return vec![p];
                    }
                    (from..=to)
                        .flat_map(|i| {
                            let (mut lo, mut hi) = (p.lo, p.hi);
                            (lo[k], hi[k]) = (i * W, (i + 1) * W);
                            let c = Area::of(vec![vec![vec![
                                Pt::new(lo[0], lo[1]),
                                Pt::new(hi[0], lo[1]),
                                Pt::new(hi[0], hi[1]),
                                Pt::new(lo[0], hi[1]),
                            ]]]);
                            meet([&p], [&c]).parts(0.0)
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
        }
        let tree = Tree::of(parts.iter());
        Tiles { parts, tree }
    }
    /// how much of `b` lies on it, in m²
    pub fn over(&self, b: &Area) -> f64 {
        meet(
            self.tree.by(b, 0.0).into_iter().map(|i| &self.parts[i]),
            [b],
        )
        .size
    }
    pub fn near(&self, b: &Area, d: f64) -> bool {
        self.tree
            .by(b, d)
            .into_iter()
            .any(|i| self.parts[i].near(b, d))
    }
}

fn thin(r: &Ring, d: f64) -> Ring {
    // between the two corners farthest apart from the first one, so that a closed outline has two ends
    let far = (0..r.len())
        .max_by_key(|&i| {
            (r[i].x as i64 - r[0].x as i64).pow(2) + (r[i].y as i64 - r[0].y as i64).pow(2)
        })
        .unwrap_or(0);
    let mut keep = vec![false; r.len() + 1];
    (keep[0], keep[far]) = (true, true);
    let at = |i: usize| {
        let p = r[i % r.len()];
        [p.x as f64, p.y as f64]
    };
    let mut todo = vec![(0, far), (far, r.len())];
    while let Some((a, b)) = todo.pop() {
        if let Some((i, x)) = (a + 1..b)
            .map(|i| (i, to_edge(at(i), at(a), at(b)).0))
            .max_by(|p, q| p.1.total_cmp(&q.1))
            && x > d
        {
            keep[i] = true;
            todo.push((a, i));
            todo.push((i, b))
        }
    }
    (0..r.len()).filter(|i| keep[*i]).map(|i| r[i]).collect()
}
pub fn hull(points: impl Iterator<Item = V2>) -> Area {
    let mut p: Vec<Pt> = points.map(pt).collect();
    p.sort_by_key(|p| (p.x, p.y));
    p.dedup();
    let turn = |a: Pt, b: Pt, c: Pt| {
        (b.x - a.x) as i64 * (c.y - a.y) as i64 - (b.y - a.y) as i64 * (c.x - a.x) as i64
    };
    let half = |it: &mut dyn Iterator<Item = &Pt>| {
        let mut h: Ring = vec![];
        for &q in it {
            while h.len() > 1 && turn(h[h.len() - 2], h[h.len() - 1], q) <= 0 {
                h.pop();
            }
            h.push(q)
        }
        h.pop();
        h
    };
    let mut h = half(&mut p.iter());
    h.extend(half(&mut p.iter().rev()));
    Area::of(
        vec![h]
            .into_iter()
            .filter(|h| h.len() > 2)
            .map(|h| vec![h])
            .collect(),
    )
}
/// how far a point is from an edge, and the nearest point on it
pub fn to_edge(p: V2, a: V2, b: V2) -> (f64, V2) {
    let u = sub(b, a);
    let q = along(
        a,
        u,
        (dot(sub(p, a), u) / dot(u, u).max(1e-12)).clamp(0.0, 1.0),
    );
    (len(sub(p, q)), q)
}
/// where along a-b another edge crosses it
fn cross(a: V2, b: V2, p: V2, q: V2) -> Option<f64> {
    let (u, v, w) = (sub(b, a), sub(q, p), sub(p, a));
    let d = u[0] * v[1] - u[1] * v[0];
    if d.abs() < 1e-12 {
        return None;
    }
    let (t, s) = (
        (w[0] * v[1] - w[1] * v[0]) / d,
        (w[0] * u[1] - w[1] * u[0]) / d,
    );
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s)).then_some(t)
}
fn edges(a: V2, b: V2, p: V2, q: V2) -> (f64, V2, V2) {
    if let Some(t) = cross(a, b, p, q) {
        let x = along(a, sub(b, a), t);
        return (0.0, x, x);
    }
    let (x, y, z, w) = (
        to_edge(a, p, q),
        to_edge(b, p, q),
        to_edge(p, a, b),
        to_edge(q, a, b),
    );
    [(x.0, a, x.1), (y.0, b, y.1), (z.0, z.1, p), (w.0, w.1, q)]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
}

fn run<'a>(
    a: impl IntoIterator<Item = &'a Area>,
    b: impl IntoIterator<Item = &'a Area>,
    rule: OverlayRule,
) -> Area {
    let mut o = Overlay::new(64);
    for a in a {
        o.add_source(&a.shapes, ShapeType::Subject)
    }
    for b in b {
        o.add_source(&b.shapes, ShapeType::Clip)
    }
    Area::of(o.overlay(rule, FillRule::NonZero))
}
pub fn join<'a>(a: impl IntoIterator<Item = &'a Area>) -> Area {
    run(a, [], OverlayRule::Subject)
}
pub fn less<'a>(a: &Area, b: impl IntoIterator<Item = &'a Area>) -> Area {
    let b: Vec<&Area> = b.into_iter().filter(|b| !a.apart(b, 0.0)).collect();
    if b.is_empty() || a.none() {
        a.clone()
    } else {
        run([a], b, OverlayRule::Difference)
    }
}
/// what the joined `a` and the joined `b` have in common
pub fn meet<'a>(
    a: impl IntoIterator<Item = &'a Area>,
    b: impl IntoIterator<Item = &'a Area>,
) -> Area {
    run(a, b, OverlayRule::Intersect)
}

/// finds boxes fast
pub struct Tree(RTree<GeomWithData<Rectangle<[f32; 2]>, u32>>);
impl Tree {
    /// boxes in metres
    pub fn new(b: impl Iterator<Item = (V2, V2)>) -> Self {
        Tree(RTree::bulk_load(
            b.enumerate()
                .filter(|(_, (l, h))| l[0] <= h[0])
                .map(|(i, (l, h))| {
                    GeomWithData::new(
                        Rectangle::from_corners(l.map(|x| x as f32), h.map(|x| x as f32)),
                        i as u32,
                    )
                })
                .collect(),
        ))
    }
    pub fn of<'a>(a: impl Iterator<Item = &'a Area>) -> Self {
        Tree::new(a.map(|a| a.bounds()))
    }
    pub fn at(&self, lo: V2, hi: V2, d: f64) -> Vec<usize> {
        if lo[0] > hi[0] {
            return vec![];
        }
        let d = d + 0.002;
        let mut v: Vec<usize> = self
            .0
            .locate_in_envelope_intersecting(&AABB::from_corners(
                lo.map(|x| (x - d) as f32),
                hi.map(|x| (x + d) as f32),
            ))
            .map(|g| g.data as usize)
            .collect();
        v.sort_unstable();
        v
    }
    pub fn by(&self, a: &Area, d: f64) -> Vec<usize> {
        let (l, h) = a.bounds();
        self.at(l, h, d)
    }
}
impl Area {
    pub fn bounds(&self) -> (V2, V2) {
        if self.none() {
            ([1.0; 2], [-1.0; 2])
        } else {
            (
                m(Pt::new(self.lo[0], self.lo[1])),
                m(Pt::new(self.hi[0], self.hi[1])),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square(x: f64, y: f64, s: f64) -> Area {
        Area::ring(&[[x, y], [x, y + s], [x + s, y + s], [x + s, y]])
    }
    #[test]
    fn joins_cuts_and_grows() {
        let (a, b) = (square(0.0, 0.0, 2.0), square(1.0, 1.0, 2.0));
        assert_eq!(
            (
                join([&a, &b]).size,
                less(&a, [&b]).size,
                meet([&a], [&b]).size
            ),
            (7.0, 3.0, 1.0)
        );
        assert_eq!(a.grow(0.5, true).size, 9.0);
        assert!((a.grow(0.5, false).size - (4.0 + 4.0 + 0.25 * 2.0 * 2f64.sqrt())).abs() < 0.01);
        assert!(a.grow(-1.1, true).none());
        let frame = less(&square(0.0, 0.0, 4.0), [&square(1.0, 1.0, 2.0)]);
        assert_eq!(
            (frame.size, frame.filled(1.0).size, frame.filled(5.0).size),
            (12.0, 12.0, 16.0)
        );
        assert!(frame.grow(-0.6, true).none());
    }
    #[test]
    fn distances() {
        let (a, b) = (square(0.0, 0.0, 2.0), square(5.0, 6.0, 1.0));
        assert_eq!(a.to(&b, 6.0).unwrap().0, 5.0);
        assert!(
            a.to(&b, 4.9).is_none()
                && a.near(&square(0.5, 0.5, 0.5), 0.0)
                && square(0.5, 0.5, 0.5).near(&a, 0.0)
        );
        assert_eq!((a.from([1.0, 1.0]), a.from([3.0, 1.0])), (0.0, 1.0));
        assert_eq!(
            Area::open([-1.0, 1.0], [6.0, 1.0], &[&a]),
            vec![([-1.0, 1.0], [0.0, 1.0]), ([2.0, 1.0], [6.0, 1.0])]
        );
        let (_, w, l) = Area::ring(&[[0.0, 0.0], [3.0, 3.0], [2.0, 4.0], [-1.0, 1.0]])
            .frame()
            .unwrap();
        assert!((w - 2f64.sqrt()).abs() < 0.01 && (l - 18f64.sqrt()).abs() < 0.01);
        let c = square(0.0, 0.0, 6.0).widest();
        assert!(len(sub(c, [3.0, 3.0])) < 0.5);
    }
}
