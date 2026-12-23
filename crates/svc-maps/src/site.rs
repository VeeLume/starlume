//! A site's collision shapes, all placed. Metres, z up, the site's own frame.
use crate::{geom::*, model::ThingKind as Kind};
use rayon::prelude::*;
use regex::RegexSet;
use rustc_hash::FxHashMap;
use sc_holotable::locations::LocationInterior;

pub type V3 = [f64; 3];
const KINDS: [(Kind, &str); 8] = [
    (
        Kind::Rubble,
        "rubble|debris|scree|/geology/|/cave/|rock|flora|damaged_|trash|garbage",
    ),
    (Kind::Stair, "stair|/steps?_|ramp([^a]|a[^r]|ar[^t]|$)"),
    (Kind::Rail, "railing|handrail|guard_?rail"),
    (Kind::Door, "door|airlock|gateway"),
    (
        Kind::Wall,
        "/wall/|/partition/|/pillar/|/column|_wall_|window|_pillar",
    ),
    (
        Kind::Ceiling,
        "ceiling|lightbox|/light|prop/light|_light_|hvac|/vent|cable|pipe",
    ),
    (Kind::Floor, "/floor/|_floor_|grate|platform|walkway|/deck"),
    (Kind::Prop, "/prop/|furniture"),
];

/// A collision shape that has a place.
pub struct Solid {
    pub geometry: usize,
    pub brush: usize,
    pub container: usize,
    pub lo: V3,
    pub hi: V3,
    /// its footprint, if it is an upright box (most are)
    pub foot: Option<Area>,
    pub corners: Vec<V3>,
    shape: usize,
    /// rock and hulls: too many faces to look at one by one
    pub big: bool,
}
/// An upward face: its corners, twice its area, and 1 for level
pub struct Face {
    pub solid: usize,
    pub p: [V3; 3],
    pub size: f64,
    pub up: f64,
}

pub struct Site {
    pub raw: LocationInterior,
    pub kind: Vec<Kind>,
    triangles: Vec<Vec<Vec<[u32; 3]>>>,
    pub solids: Vec<Solid>,
    pub faces: Vec<Face>,
    pub tree: Tree,
}

pub fn put(m: &[[f64; 4]; 3], p: V3) -> V3 {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}
fn normal(p: &[V3; 3]) -> V3 {
    let (a, b): (V3, V3) = (
        std::array::from_fn(|i| p[1][i] - p[0][i]),
        std::array::from_fn(|i| p[2][i] - p[0][i]),
    );
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn flat(p: V3) -> V2 {
    [p[0], p[1]]
}

impl Site {
    pub fn new(raw: LocationInterior) -> Self {
        let set = RegexSet::new(KINDS.map(|k| k.1)).unwrap();
        let kind = raw
            .geometry
            .iter()
            .map(|g| {
                set.matches(&g.path)
                    .iter()
                    .next()
                    .map_or(Kind::Other, |i| KINDS[i].0)
            })
            .collect();
        type Triangles = (Vec<[f32; 3]>, Vec<[u32; 3]>);
        let shapes: Vec<Vec<Triangles>> = raw
            .geometry
            .par_iter()
            .map(|g| {
                g.shapes
                    .iter()
                    .map(|s| {
                        let (v, i) = s.triangles();
                        (v, i.as_chunks::<3>().0.to_vec())
                    })
                    .collect()
            })
            .collect();
        let solids: Vec<Solid> = raw
            .brushes
            .par_iter()
            .enumerate()
            .flat_map_iter(|(n, b)| {
                shapes[b.geometry]
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| !s.1.is_empty())
                    .map(move |(shape, (v, t))| {
                        let corners: Vec<V3> = v
                            .iter()
                            .map(|p| put(&b.transform, p.map(f64::from)))
                            .collect();
                        let edge = |f: fn(f64, f64) -> f64, o: f64| {
                            corners
                                .iter()
                                .fold([o; 3], |a, p| std::array::from_fn(|i| f(a[i], p[i])))
                        };
                        Solid {
                            geometry: b.geometry,
                            brush: n,
                            container: b.container,
                            lo: edge(f64::min, f64::MAX),
                            hi: edge(f64::max, f64::MIN),
                            foot: foot(&corners),
                            corners,
                            shape,
                            big: t.len() > 1500,
                        }
                    })
            })
            .collect();
        let triangles: Vec<Vec<Vec<[u32; 3]>>> = shapes
            .into_iter()
            .map(|g| g.into_iter().map(|s| s.1).collect())
            .collect();
        let faces = solids
            .par_iter()
            .enumerate()
            .filter(|(_, s)| !s.big)
            .flat_map_iter(|(i, s)| {
                // a mirrored part has its faces inside out
                let m = &raw.brushes[s.brush].transform;
                let turned = if det(m) < 0.0 { -1.0 } else { 1.0 };
                triangles[s.geometry][s.shape].iter().filter_map(move |t| {
                    let p = t.map(|k| s.corners[k as usize]);
                    let n = normal(&p);
                    let size = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    let up = turned * n[2] / (size + 1e-12);
                    (up > 0.7).then_some(Face {
                        solid: i,
                        p,
                        size,
                        up,
                    })
                })
            })
            .collect();
        let tree = Tree::new(solids.iter().map(|s| (flat(s.lo), flat(s.hi))));
        Site {
            kind,
            triangles,
            faces,
            tree,
            solids,
            raw,
        }
    }
    pub fn kind(&self, i: usize) -> Kind {
        self.kind[self.solids[i].geometry]
    }
    pub fn faces_of(&self, i: usize) -> usize {
        self.triangles[self.solids[i].geometry][self.solids[i].shape].len()
    }
    pub fn hull(&self, i: usize) -> Area {
        hull(self.solids[i].corners.iter().map(|p| flat(*p)))
    }
    /// a shape cut at a height; nothing if it does not reach there
    pub fn cut(&self, i: usize, z: f64) -> Option<Area> {
        let s = &self.solids[i];
        if s.lo[2] >= z || s.hi[2] <= z {
            return None;
        }
        if let Some(f) = &s.foot {
            return Some(f.clone());
        }
        let t = &self.triangles[s.geometry][s.shape];
        let a = section(&s.corners, t, z + 1.234e-5);
        let a = if t.len() > 600 { a.simple(0.12) } else { a };
        (!a.none()).then_some(a)
    }
}
fn det(m: &[[f64; 4]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// Eight corners whose lower four lie level under the upper four.
fn foot(c: &[V3]) -> Option<Area> {
    if c.len() != 8 {
        return None;
    }
    let mut q = c.to_vec();
    q.sort_by(|a, b| a[2].total_cmp(&b[2]));
    let mid = |p: &[V3]| {
        [
            p.iter().map(|p| p[0]).sum::<f64>() / 4.0,
            p.iter().map(|p| p[1]).sum::<f64>() / 4.0,
        ]
    };
    let (a, b) = (mid(&q[..4]), mid(&q[4..]));
    if q[3][2] - q[0][2] >= 0.01
        || q[7][2] - q[4][2] >= 0.01
        || (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) >= 0.01
    {
        return None;
    }
    let mut p: Vec<V2> = q[..4].iter().map(|p| flat(*p)).collect();
    p.sort_by(|x, y| {
        (x[1] - a[1])
            .atan2(x[0] - a[0])
            .total_cmp(&(y[1] - a[1]).atan2(y[0] - a[0]))
    });
    let f = Area::ring(&p);
    (!f.none()).then_some(f)
}

/// The exact cut of a closed shape at height `z`: every face that is crossed gives a piece of the outline, and
/// the pieces are chained by the mesh edge they start and end on.
fn section(v: &[V3], t: &[[u32; 3]], z: f64) -> Area {
    let mut next: FxHashMap<(u32, u32), Vec<(u32, u32)>> = FxHashMap::default();
    let mut order = vec![];
    for f in t {
        let up = f.map(|k| v[k as usize][2] > z);
        let n = up.iter().filter(|x| **x).count();
        if n == 0 || n == 3 {
            continue;
        }
        let lone = up.iter().position(|x| *x == (n == 1)).unwrap();
        let (a, b, c) = (f[lone], f[(lone + 1) % 3], f[(lone + 2) % 3]);
        let edge = |x: u32, y: u32| (x.min(y), x.max(y));
        let (p, q) = if n == 1 {
            (edge(a, b), edge(a, c))
        } else {
            (edge(a, c), edge(a, b))
        };
        next.entry(p).or_default().push(q);
        order.push(p);
    }
    let at = |e: (u32, u32)| {
        let (p, q) = (v[e.0 as usize], v[e.1 as usize]);
        let f = (z - p[2]) / (q[2] - p[2]);
        pt([p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f])
    };
    let mut rings = vec![];
    for s in order {
        let mut r = vec![];
        let mut e = s;
        while let Some(q) = next.get_mut(&e).and_then(Vec::pop) {
            r.push(at(e));
            e = q;
            if e == s {
                break;
            }
        }
        if e != s {
            r.push(at(e))
        }
        r.dedup();
        if r.len() > 2 {
            rings.push(r)
        }
    }
    Area::odd(rings)
}
