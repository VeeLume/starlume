//! Where one can walk.
//!
//! - ground: up-facing collision faces, joined per height, and ramps in strips of 0.3 m of height
//! - free: ground minus what stands 0.45 to 1.8 m above it, grown by a body's radius
//! - walked: free ground reached from where the game puts players and from what they use, steps up to 0.45 m
//! - the game's own navigation mesh only where that finds nothing: caves and rock
use crate::{
    geom::*,
    model::{PlaceKind, ThingKind as Kind},
    places::Places,
    site::*,
};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;

const STEP: f64 = 0.45;
const BODY: f64 = 0.3;
/// a wall keeps two free areas at least two bodies apart, so a smaller gap is only a sill
const SILL: f64 = 0.5;
/// the widest sill of a door that is no part of the building
const LEAP: f64 = 1.0;
/// rock and hull plates are taller than any ramp
const TALL: f64 = 12.0;
/// how far below something to use its floor may lie, where gravity pulls elsewhere
const DROP: f64 = 10.0;

pub struct Ground {
    pub z: (f64, f64),
    pub shape: Area,
}
/// A stretch of walked ground: where a body's middle can be, the ground up to what blocks it, what it joins, and
/// the ground it lies on (none for the game's mesh and for sills).
pub struct Piece {
    pub on: Option<usize>,
    pub z: (f64, f64),
    pub free: Area,
    pub full: Area,
    pub next: FxHashSet<usize>,
}
/// Stairs as one draws them.
pub struct Flight {
    pub z: (f64, f64),
    pub steps: Vec<(f64, Area)>,
    pub edges: Vec<(V2, V2)>,
    pub line: Option<(V2, V2)>,
    low: Area,
    top: Area,
}
struct Stair {
    z: (f64, f64),
    treads: Vec<Area>,
    a: V2,
    b: V2,
}
/// A place to start from. Something that may lie on a table needs real ground around it; `drops` if its floor may lie far below.
#[derive(Clone, Copy)]
pub struct Seed {
    pub at: V3,
    pub least: f64,
    pub drops: bool,
}

pub struct Walk<'a> {
    s: &'a Site,
    /// shapes that are a stair, and shapes that are a ramp: drawn as floor, not as things
    pub tread: Vec<bool>,
    pub slope: Vec<bool>,
    pub ground: Vec<Ground>,
    tree: Tree,
    free: Vec<Option<Vec<Area>>>,
    pub flights: Vec<Flight>,
    /// the shut doors of closets, as walls
    pub bars: Vec<(f64, Area)>,
}

fn mid(z: (f64, f64)) -> f64 {
    (z.0 + z.1) / 2.0
}
fn triangle(p: &[V3; 3]) -> Area {
    Area::ring(&p.map(flat))
}

/// Where to start: where the game puts players, what they walk through, and what they use. Enemies step out of a
/// closet into a room, so the ground in front of its door counts, on the side away from the closet's own parts.
pub fn seeds(s: &Site, p: &Places) -> Vec<Seed> {
    let by_closet = |a: &V3| {
        p.closets
            .iter()
            .any(|c| len(sub(flat(*a), c.at)) < 1.2 && (a[2] - c.z).abs() < 3.0)
    };
    let mut r: Vec<Seed> = p
        .starts
        .iter()
        .filter(|a| !by_closet(a))
        .map(|a| Seed {
            at: *a,
            least: 0.0,
            drops: false,
        })
        .collect();
    // ladders and repair spots hang in shafts, above ceilings
    r.extend(p.used.iter().map(|u| {
        let hangs = matches!(u.kind, PlaceKind::Repair | PlaceKind::Ladder);
        Seed {
            at: u.at,
            least: if hangs { 5.0 } else { 4.0 },
            drops: !hangs,
        }
    }));
    for c in &p.closets {
        let v = [-c.u[1], c.u[0]];
        let own: Vec<f64> = s
            .solids
            .iter()
            .filter(|x| x.container == c.container)
            .map(|x| [(x.lo[0] + x.hi[0]) / 2.0, (x.lo[1] + x.hi[1]) / 2.0])
            .filter(|m| len(sub(*m, c.at)) < 8.0)
            .map(|m| dot(sub(m, c.at), v))
            .collect();
        let side = own.iter().sum::<f64>() / own.len().max(1) as f64;
        let mut add = |o: f64, least: f64| {
            let q = along(c.at, v, o);
            r.push(Seed {
                at: [q[0], q[1], c.z + 0.3],
                least,
                drops: false,
            })
        };
        if side.abs() > 0.4 {
            add(-side.signum(), 3.0)
        } else {
            add(-1.0, 20.0);
            add(1.0, 20.0)
        }
    }
    r
}

impl Flight {
    pub fn ends(&self) -> [(f64, &Area); 2] {
        [(self.z.0, &self.low), (self.z.1, &self.top)]
    }
}

impl<'a> Walk<'a> {
    pub fn new(s: &'a Site, places: &Places) -> Self {
        let bars = places
            .closets
            .iter()
            .map(|c| {
                let n = [-c.u[1] * 0.18, c.u[0] * 0.18];
                let (a, b) = (
                    along(c.at, c.u, -c.width / 2.0),
                    along(c.at, c.u, c.width / 2.0),
                );
                (
                    c.z,
                    Area::ring(&[sub(a, n), sub(b, n), along(b, n, 1.0), along(a, n, 1.0)]),
                )
            })
            .collect();
        let (stairs, brushes) = stairs(s);
        let tread: Vec<bool> = s
            .solids
            .iter()
            .map(|x| brushes.contains(&x.brush))
            .collect();
        let mut slope = vec![false; s.solids.len()];
        // level ground
        let mut by: BTreeMap<i32, Vec<Area>> = BTreeMap::new();
        for f in s.faces.iter().filter(|f| f.up > 0.985 && f.size > 0.02) {
            by.entry(((f.p[0][2] + f.p[1][2] + f.p[2][2]) / 0.15).round() as i32)
                .or_default()
                .push(triangle(&f.p))
        }
        let level: Vec<(f64, Vec<Area>)> = by
            .par_iter()
            .map(|(k, t)| (*k as f64 * 0.05, join(t).parts(0.1)))
            .collect();
        let mut ground: Vec<Ground> = level
            .into_iter()
            .flat_map(|(z, a)| a.into_iter().map(move |shape| Ground { z: (z, z), shape }))
            .collect();
        // ramps
        let steep: Vec<&Face> = s
            .faces
            .iter()
            .filter(|f| f.up <= 0.985 && f.size > 0.3 && !tread[f.solid])
            .collect();
        let ramps: Vec<(usize, Vec<Ground>)> = steep
            .par_chunk_by(|a, b| a.solid == b.solid)
            .filter(|t| {
                let x = &s.solids[t[0].solid];
                t.len() < 60 && s.kind(t[0].solid) != Kind::Rubble && x.hi[2] - x.lo[2] < TALL
            })
            .map(|t| (t[0].solid, ramp(t)))
            .collect();
        for (i, r) in ramps {
            slope[i] = r.iter().map(|g| g.shape.size).sum::<f64>() > 0.6 * s.hull(i).size;
            ground.extend(r);
        }
        let tree = Tree::of(ground.iter().map(|g| &g.shape));
        let flights = flights(stairs, &ground, &tree);
        Walk {
            s,
            tread,
            slope,
            free: vec![None; ground.len()],
            ground,
            tree,
            flights,
            bars,
        }
    }
    /// Work out where one can stand on these pieces of ground.
    fn clear(&mut self, which: impl IntoIterator<Item = usize>) {
        let mut todo: Vec<usize> = which
            .into_iter()
            .filter(|i| self.free[*i].is_none())
            .collect();
        todo.sort_unstable();
        todo.dedup();
        let done: Vec<Vec<Area>> = todo
            .par_iter()
            .map(|i| self.stand(&self.ground[*i]))
            .collect();
        for (i, f) in todo.into_iter().zip(done) {
            self.free[i] = Some(f)
        }
    }
    fn stand(&self, g: &Ground) -> Vec<Area> {
        let (s, z) = (self.s, mid(g.z));
        let (lo, hi) = (z + STEP, z + 1.8);
        let mut over = vec![];
        for i in s.tree.by(&g.shape, BODY) {
            let x = &s.solids[i];
            if x.lo[2] >= hi || x.hi[2] <= lo || (x.hi[0] - x.lo[0]).max(x.hi[1] - x.lo[1]) < 0.35 {
                continue;
            }
            if let Some(f) = &x.foot {
                if g.shape.near(f, BODY) {
                    over.push(f.clone())
                }
                continue;
            }
            if !g.shape.near(
                &Area::ring(&[
                    [x.lo[0], x.lo[1]],
                    [x.hi[0], x.lo[1]],
                    [x.hi[0], x.hi[1]],
                    [x.lo[0], x.hi[1]],
                ]),
                BODY,
            ) {
                continue;
            }
            let (a, b) = (lo.max(x.lo[2]), hi.min(x.hi[2]));
            if x.big {
                over.extend(s.cut(i, (a + b) / 2.0));
                continue;
            } // rock: one cut will do
            let cuts: Vec<f64> = ((lo * 4.0).ceil() as i32..=(hi * 4.0).floor() as i32)
                .map(|k| k as f64 / 4.0)
                .filter(|k| x.lo[2] < *k && *k < x.hi[2])
                .collect();
            if cuts.is_empty() {
                over.push(s.hull(i))
            } else {
                over.extend(cuts.into_iter().filter_map(|k| s.cut(i, k)))
            }
        }
        over.extend(
            self.bars
                .iter()
                .filter(|(b, a)| (g.z.0 - b).abs() < 1.2 && g.shape.near(a, BODY))
                .map(|b| b.1.clone()),
        );
        if over.is_empty() {
            return vec![g.shape.clone()];
        }
        less(&g.shape, [&join(&over).grow(BODY, false)]).parts(0.02)
    }

    /// Ground reached from the seeds, in waves.
    pub fn walk(&mut self, seeds: &[Seed]) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = vec![];
        let mut id: FxHashMap<(usize, usize), usize> = FxHashMap::default();
        let mut wave: Vec<usize> = vec![];

        // the ground at the feet of each seed: nearest height first
        let under = |w: &Self,
                     q: &Seed,
                     d: f64,
                     fits: &dyn Fn((f64, f64)) -> bool,
                     key: &dyn Fn((f64, f64)) -> f64| {
            let p = flat(q.at);
            let mut c: Vec<usize> = w
                .tree
                .at(p, p, d)
                .into_iter()
                .filter(|i| fits(w.ground[*i].z) && w.ground[*i].shape.from(p) <= d)
                .collect();
            c.sort_by(|a, b| key(w.ground[*a].z).total_cmp(&key(w.ground[*b].z)));
            c
        };
        let mut left = vec![];
        for drop in [false, true] {
            let from: Vec<Seed> = if drop {
                std::mem::take(&mut left)
            } else {
                seeds.to_vec()
            };
            let c: Vec<Vec<usize>> = from
                .par_iter()
                .map(|q| {
                    let z = q.at[2];
                    if drop {
                        under(self, q, 0.0, &|g| g.1 < z && g.0 > z - DROP, &|g| -g.1)
                    } else {
                        under(self, q, 1.0, &|g| g.0 - 0.6 < z && z < g.1 + 2.2, &|g| {
                            (g.1 - z).abs()
                        })
                    }
                })
                .collect();
            self.clear(c.iter().flatten().copied());
            for (q, c) in from.iter().zip(&c) {
                let (d, least) = if drop { (0.5, 20.0) } else { (1.0, q.least) };
                let hit = c.iter().find_map(|&i| {
                    self.free[i]
                        .as_ref()
                        .unwrap()
                        .iter()
                        .position(|f| f.size >= least && f.from(flat(q.at)) < d)
                        .map(|j| (i, j))
                });
                match hit {
                    Some(k) => {
                        wave.push(self.piece(k, &mut id, &mut pieces));
                    }
                    None if q.drops && !drop => left.push(*q),
                    None => {}
                }
            }
        }
        wave.sort_unstable();
        wave.dedup();

        let mut used = FxHashSet::default();
        let mut sills: BTreeMap<(usize, usize), (f64, Area)> = BTreeMap::new();
        while !wave.is_empty() {
            let old = pieces.len();
            // what lies next to it, a step up or down
            let around: Vec<Vec<usize>> = wave
                .par_iter()
                .map(|&w| {
                    let (p, z) = (&pieces[w].free, pieces[w].z);
                    self.tree
                        .by(p, LEAP)
                        .into_iter()
                        .filter(|&i| {
                            let g = self.ground[i].z;
                            g.0 - z.1 <= STEP
                                && z.0 - g.1 <= STEP
                                && p.near(&self.ground[i].shape, LEAP)
                        })
                        .collect()
                })
                .collect();
            self.clear(around.iter().flatten().copied());
            type Hit = ((usize, usize), Option<Area>);
            let hits: Vec<Vec<Hit>> = wave
                .par_iter()
                .zip(&around)
                .map(|(&w, a)| {
                    let (p, z) = (&pieces[w].free, pieces[w].z);
                    let mut r = vec![];
                    for &i in a {
                        for (j, f) in self.free[i].as_ref().unwrap().iter().enumerate() {
                            if id.get(&(i, j)) == Some(&w) {
                                continue;
                            }
                            let Some((d, a, b)) = p.to(f, LEAP) else {
                                continue;
                            };
                            if d <= SILL {
                                r.push(((i, j), None));
                                continue;
                            }
                            // a wider gap is crossed at one height only, and only where nothing stands in it
                            if f.size < 1.0
                                || p.size < 1.0
                                || (mid(self.ground[i].z) - mid(z)).abs() > 0.15
                                || self.blocked(a, b, mid(z))
                            {
                                continue;
                            }
                            r.push((
                                (i, j),
                                Some(meet([&p.grow(d + 0.05, false)], [&f.grow(d + 0.05, false)])),
                            ));
                        }
                    }
                    r
                })
                .collect();
            for (&w, hits) in wave.iter().zip(hits) {
                for (k, sill) in hits {
                    let n = self.piece(k, &mut id, &mut pieces);
                    if let Some(a) = sill {
                        if pieces[w].next.contains(&n) {
                            continue;
                        }
                        sills
                            .entry((w.min(n), w.max(n)))
                            .or_insert((mid(pieces[w].z), a));
                    }
                    pieces[w].next.insert(n);
                    pieces[n].next.insert(w);
                }
            }
            // a recognised stair joins the ground at its two ends, however steep its steps are
            for f in 0..self.flights.len() {
                for up in [true, false] {
                    if used.contains(&(f, up)) {
                        continue;
                    }
                    let q = &self.flights[f];
                    let ((e, ze), (o, zo)) = if up {
                        ((&q.low, q.z.0), (&q.top, q.z.1))
                    } else {
                        ((&q.top, q.z.1), (&q.low, q.z.0))
                    };
                    let Some(&w) = wave.iter().find(|&&w| {
                        (mid(pieces[w].z) - ze).abs() < 0.4 && pieces[w].free.near(e, 0.8)
                    }) else {
                        continue;
                    };
                    used.insert((f, up));
                    let o = o.clone();
                    let c: Vec<usize> = self
                        .tree
                        .by(&o, 0.8)
                        .into_iter()
                        .filter(|&i| {
                            (mid(self.ground[i].z) - zo).abs() < 0.4
                                && self.ground[i].shape.near(&o, 0.8)
                        })
                        .collect();
                    self.clear(c.iter().copied());
                    for i in c {
                        for j in 0..self.free[i].as_ref().unwrap().len() {
                            if !self.free[i].as_ref().unwrap()[j].near(&o, 0.8) {
                                continue;
                            }
                            let n = self.piece((i, j), &mut id, &mut pieces);
                            if n != w {
                                pieces[w].next.insert(n);
                                pieces[n].next.insert(w);
                            }
                        }
                    }
                }
            }
            wave = (old..pieces.len()).collect();
        }
        // the ground of a piece reaches up to what blocks it
        let full: Vec<Area> = pieces
            .par_iter()
            .map(|p| {
                meet(
                    [&p.free.grow(BODY + 0.03, true)],
                    [&self.ground[p.on.unwrap()].shape],
                )
            })
            .collect();
        for (p, f) in pieces.iter_mut().zip(full) {
            p.full = f
        }
        for ((a, b), (z, shape)) in sills {
            let n = pieces.len();
            pieces[a].next.insert(n);
            pieces[b].next.insert(n);
            pieces.push(Piece {
                on: None,
                z: (z, z),
                free: shape.clone(),
                full: shape,
                next: [a, b].into_iter().collect(),
            });
        }
        pieces
    }
    fn piece(
        &self,
        k: (usize, usize),
        id: &mut FxHashMap<(usize, usize), usize>,
        pieces: &mut Vec<Piece>,
    ) -> usize {
        *id.entry(k).or_insert_with(|| {
            pieces.push(Piece {
                on: Some(k.0),
                z: self.ground[k.0].z,
                free: self.free[k.0].as_ref().unwrap()[k.1].clone(),
                full: Area::default(),
                next: FxHashSet::default(),
            });
            pieces.len() - 1
        })
    }
    /// something stands between two points, at the height of a body
    fn blocked(&self, a: V2, b: V2, z: f64) -> bool {
        let (lo, hi) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        self.s.tree.at(lo, hi, 0.0).into_iter().any(|i| {
            let x = &self.s.solids[i];
            if x.lo[2] >= z + 1.6 || x.hi[2] <= z + STEP {
                return false;
            }
            let (mut t0, mut t1) = (0.0f64, 1.0f64);
            for k in 0..2 {
                let d = b[k] - a[k];
                if d.abs() < 1e-9 {
                    if a[k] < x.lo[k] || a[k] > x.hi[k] {
                        return false;
                    }
                    continue;
                }
                let (p, q) = ((x.lo[k] - a[k]) / d, (x.hi[k] - a[k]) / d);
                (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
            }
            t0 <= t1
        })
    }
    /// The game's own navigation mesh as walked ground, in bands of half a metre. It also lies on ceilings and roofs:
    /// only what joins up with a seed counts.
    fn mesh(&self, seeds: &[Seed]) -> Vec<Piece> {
        // an area has one mesh per kind of walker; people are 1, and some areas only have another
        let mut best: FxHashMap<usize, u8> = FxHashMap::default();
        let rank = |a: u8| if a == 1 { 0 } else { a };
        for f in &self.s.raw.floors {
            let e = best.entry(f.area).or_insert(f.agent);
            if rank(f.agent) < rank(*e) {
                *e = f.agent
            }
        }
        let mut by: BTreeMap<i32, Vec<Area>> = BTreeMap::new();
        for f in self
            .s
            .raw
            .floors
            .iter()
            .filter(|f| best[&f.area] == f.agent)
        {
            for t in f.indices.as_chunks::<3>().0 {
                let p = t.map(|i| f.positions[i as usize].map(f64::from));
                by.entry(((p[0][2] + p[1][2] + p[2][2]) / 1.5).round() as i32)
                    .or_default()
                    .push(triangle(&p));
            }
        }
        let parts: Vec<(f64, Vec<Area>)> = by
            .par_iter()
            .map(|(k, t)| (*k as f64 / 2.0, join(t).parts(0.3)))
            .collect();
        let mut r: Vec<Piece> = parts
            .into_iter()
            .flat_map(|(z, a)| {
                a.into_iter().map(move |free| Piece {
                    on: None,
                    z: (z, z),
                    full: free.grow(BODY + 0.12, false),
                    free,
                    next: FxHashSet::default(),
                })
            })
            .collect();
        let tree = Tree::of(r.iter().map(|p| &p.free));
        let next: Vec<FxHashSet<usize>> = r
            .par_iter()
            .enumerate()
            .map(|(i, p)| {
                tree.by(&p.free, 0.3)
                    .into_iter()
                    .filter(|&j| {
                        j != i && (r[j].z.0 - p.z.0).abs() <= 0.55 && p.free.near(&r[j].free, 0.3)
                    })
                    .collect()
            })
            .collect();
        let mut todo: Vec<usize> = seeds
            .par_iter()
            .filter_map(|q| {
                let p = flat(q.at);
                tree.at(p, p, 2.0)
                    .into_iter()
                    .filter(|&i| (-1.0..2.4).contains(&(q.at[2] - r[i].z.0)))
                    .map(|i| (r[i].free.from(p), i))
                    .filter(|c| c.0 <= 2.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|c| c.1)
            })
            .collect();
        let mut keep = FxHashSet::default();
        while let Some(k) = todo.pop() {
            if keep.insert(k) {
                todo.extend(&next[k])
            }
        }
        for (p, n) in r.iter_mut().zip(next) {
            p.next = n
        }
        only(r, |i| keep.contains(&i))
    }
    /// My walk over the real floors, plus the game's mesh where that finds nothing.
    pub fn both(&mut self, seeds: &[Seed]) -> Vec<Piece> {
        let mut w = self.walk(seeds);
        let m = self.mesh(seeds);
        let tree = Tree::of(w.iter().map(|p| &p.full));
        let known: Vec<bool> = m
            .par_iter()
            .map(|p| {
                let c: Vec<&Area> = tree
                    .by(&p.free, 0.0)
                    .into_iter()
                    .map(|i| &w[i])
                    .filter(|q| (q.z.0 - p.z.0).abs() < 0.8 || (q.z.1 - p.z.0).abs() < 0.8)
                    .map(|q| &q.full)
                    .collect();
                !c.is_empty() && meet(c, [&p.free]).size >= 0.5 * p.free.size
            })
            .collect();
        let n = w.len();
        w.extend(only(m, |i| !known[i]).into_iter().map(|p| Piece {
            next: p.next.iter().map(|i| i + n).collect(),
            ..p
        }));
        w
    }
}

/// those pieces, with their numbers put right
fn only(p: Vec<Piece>, keep: impl Fn(usize) -> bool) -> Vec<Piece> {
    let mut at = vec![None; p.len()];
    let mut n = 0;
    for (i, a) in at.iter_mut().enumerate() {
        if keep(i) {
            *a = Some(n);
            n += 1
        }
    }
    p.into_iter()
        .enumerate()
        .filter(|(i, _)| at[*i].is_some())
        .map(|(_, p)| Piece {
            next: p.next.iter().filter_map(|i| at[*i]).collect(),
            ..p
        })
        .collect()
}

/// Placed parts whose upper faces climb evenly.
fn stairs(s: &Site) -> (Vec<Stair>, FxHashSet<usize>) {
    let mut tall: Vec<(f64, f64)> = vec![(f64::MAX, f64::MIN); s.raw.brushes.len()];
    let mut own: Vec<Vec<usize>> = vec![vec![]; tall.len()];
    for (i, x) in s.solids.iter().enumerate() {
        let t = &mut tall[x.brush];
        *t = (t.0.min(x.lo[2]), t.1.max(x.hi[2]));
        own[x.brush].push(i)
    }
    let found: Vec<(usize, Stair)> = s
        .faces
        .par_chunk_by(|a, b| s.solids[a.solid].brush == s.solids[b.solid].brush)
        .filter_map(|t| {
            let n = s.solids[t[0].solid].brush;
            let h = tall[n].1 - tall[n].0;
            if !(0.4..9.0).contains(&h)
                || matches!(s.kind(t[0].solid), Kind::Ceiling | Kind::Rubble)
            {
                return None;
            }
            let mut by: BTreeMap<i32, Vec<&Face>> = BTreeMap::new();
            for f in t
                .iter()
                .filter(|f| f.up > 0.985 && f.size > 1e-6 && s.faces_of(f.solid) <= 400)
            {
                by.entry(((f.p[0][2] + f.p[1][2] + f.p[2][2]) / 0.09).round() as i32)
                    .or_default()
                    .push(f)
            }
            if by
                .values()
                .filter(|f| f.iter().any(|f| f.size > 0.08))
                .count()
                < 3
            {
                return None;
            }
            let treads: Vec<(f64, Area, Area, f64)> = by
                .into_iter()
                .filter_map(|(k, f)| {
                    let p = join(&f.iter().map(|f| triangle(&f.p)).collect::<Vec<_>>());
                    if p.size <= 0.12 || p.size >= 8.0 {
                        return None;
                    }
                    let (c, w, l) = p.frame()?;
                    (p.size >= 0.8 * w * l && 0.15 < w && w < 0.75 && l > 0.6)
                        .then(|| (k as f64 * 0.03, p, Area::ring(&c), l))
                })
                .collect();
            // the longest run of even steps
            let (mut best, mut from) = (0..0, 0);
            for i in 0..treads.len() {
                if i > 0 {
                    let (a, b) = (&treads[i - 1], &treads[i]);
                    if !(0.09..0.4).contains(&(b.0 - a.0))
                        || (b.3 - a.3).abs() > 0.25 * b.3
                        || !a.1.near(&b.1, 0.35)
                    {
                        from = i
                    }
                }
                if i + 1 - from > best.len() {
                    best = from..i + 1
                }
            }
            if best.len() < 3 {
                return None;
            }
            let r = &treads[best];
            let (a, b) = (&r[0], &r[r.len() - 1]);
            let (ca, cb) = (a.1.centre(), b.1.centre());
            // the stepped foot of a wall is no stair: nobody can stand on its top step
            let blocked = own[n].iter().any(|&i| {
                [0.6, 1.1, 1.6]
                    .iter()
                    .any(|h| s.cut(i, b.0 + h).is_some_and(|c| c.from(cb) < BODY))
            });
            (len(sub(ca, cb)) >= 0.5 && !blocked).then(|| {
                (
                    n,
                    Stair {
                        z: (a.0, b.0),
                        a: ca,
                        b: cb,
                        treads: r.iter().map(|t| t.2.clone()).collect(),
                    },
                )
            })
        })
        .collect();
    let brushes = found.iter().map(|f| f.0).collect();
    (found.into_iter().map(|f| f.1).collect(), brushes)
}

/// The sloped faces of a shape as ground: wide enough for a person (not a beam), and in strips of 0.3 m of height, so
/// that one steps on and off where it is level with the floor, not anywhere along it.
fn ramp(t: &[&Face]) -> Vec<Ground> {
    let flats: Vec<Area> = t.iter().map(|f| triangle(&f.p)).collect();
    let wide: Vec<Area> = join(&flats)
        .parts(0.8)
        .into_iter()
        .filter(|p| p.grow(-BODY, false).size > 0.05)
        .collect();
    if wide.is_empty() {
        return vec![];
    }
    let mut by: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
    let slope = |f: &Face| {
        let [a, b, c] = f.p;
        let (u, v): (V3, V3) = (
            std::array::from_fn(|i| b[i] - a[i]),
            std::array::from_fn(|i| c[i] - a[i]),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        [-n[0] / n[2], -n[1] / n[2]]
    };
    for (i, f) in t.iter().enumerate() {
        let g = slope(f);
        let l = (1.0 + dot(g, g)).sqrt();
        by.entry(g.map(|x| (x / l * 10.0).round() as i32))
            .or_default()
            .push(i)
    }
    let mut out = vec![];
    for f in by.values() {
        let n = f.len() as f64;
        let g = f
            .iter()
            .map(|i| slope(t[*i]))
            .fold([0.0; 2], |a, b| [a[0] + b[0] / n, a[1] + b[1] / n]);
        let h = len(g);
        let (u, v) = ([g[0] / h, g[1] / h], [-g[1] / h, g[0] / h]);
        let p: Vec<V3> = f.iter().flat_map(|i| t[*i].p).collect();
        let mean = |k: usize| p.iter().map(|p| p[k]).sum::<f64>() / p.len() as f64;
        let (o, zo) = ([mean(0), mean(1)], mean(2));
        let (lo, hi) = p
            .iter()
            .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[2]), a.1.max(p[2])));
        let far = 60.0 + p.iter().map(|p| len(sub(flat(*p), o))).fold(0.0, f64::max);
        let face = meet(f.iter().map(|i| &flats[*i]), &wide);
        let k = ((hi - lo) / 0.3 - 0.01).ceil().max(1.0) as i32;
        let at = |z: f64, s: f64| along(along(o, u, (z - zo) / h), v, s);
        for i in 0..k {
            let (a, b) = (
                lo + (hi - lo) * i as f64 / k as f64,
                lo + (hi - lo) * (i + 1) as f64 / k as f64,
            );
            let (x, y) = (
                if i == 0 { a - 9.0 } else { a },
                if i == k - 1 { b + 9.0 } else { b },
            );
            out.extend(
                meet(
                    [&Area::ring(&[
                        at(x, -far),
                        at(y, -far),
                        at(y, far),
                        at(x, far),
                    ])],
                    [&face],
                )
                .parts(0.02)
                .into_iter()
                .map(|shape| Ground { z: (a, b), shape }),
            );
        }
    }
    out
}

/// Parts side by side or one after the other become a flight. Each keeps its outline, the front edge of every step
/// and the line it climbs.
fn flights(stairs: Vec<Stair>, ground: &[Ground], tree: &Tree) -> Vec<Flight> {
    let way: Vec<V2> = stairs
        .iter()
        .map(|q| {
            let d = sub(q.b, q.a);
            let l = len(d);
            [d[0] / l, d[1] / l]
        })
        .collect();
    let whole: Vec<Area> = stairs.iter().map(|q| join(&q.treads)).collect();
    let near = Tree::of(whole.iter());
    let mut up: Vec<usize> = (0..stairs.len()).collect();
    fn root(up: &[usize], mut i: usize) -> usize {
        while up[i] != i {
            i = up[i]
        }
        i
    }
    for i in 0..stairs.len() {
        for j in near.by(&whole[i], 0.4) {
            let (q, r, u) = (&stairs[i], &stairs[j], way[i]);
            if j <= i || dot(u, way[j]) < 0.97 || !whole[i].near(&whole[j], 0.4) {
                continue;
            }
            let beside = (q.z.0 - r.z.0).abs() < 0.25 && (q.z.1 - r.z.1).abs() < 0.25;
            let d = sub(q.a, r.a);
            let rise = |a: f64| 0.05 < a && a < 0.45;
            if beside
                || (d[0] * u[1] - d[1] * u[0]).abs() < 0.5
                    && (rise(r.z.0 - q.z.1) || rise(q.z.0 - r.z.1))
            {
                let (a, b) = (root(&up, i), root(&up, j));
                up[a] = b
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..stairs.len() {
        groups.entry(root(&up, i)).or_default().push(i)
    }
    groups
        .values()
        .filter_map(|g| {
            let u = way[g[0]];
            let n = [-u[1], u[0]];
            let mut by: BTreeMap<i32, Vec<(&Area, f64)>> = BTreeMap::new();
            for q in g.iter().map(|i| &stairs[*i]) {
                for (k, p) in q.treads.iter().enumerate() {
                    let z = q.z.0 + (q.z.1 - q.z.0) * k as f64 / (q.treads.len() - 1) as f64;
                    by.entry((z / 0.12).round() as i32)
                        .or_default()
                        .push((p, z));
                }
            }
            let t: Vec<(f64, Area)> = by
                .values()
                .map(|l| {
                    (
                        l.iter().map(|x| x.1).sum::<f64>() / l.len() as f64,
                        join(l.iter().map(|x| x.0)),
                    )
                })
                .collect();
            let size: f64 = t.iter().map(|x| x.1.size).sum();
            let last = t.len() - 1;
            let steps: Vec<(f64, Area)> = t
                .iter()
                .enumerate()
                .filter_map(|(i, (z, p))| {
                    // level with the floor it starts from or leads to: no step
                    if (i == 0 || i == last)
                        && tree.by(p, 0.0).into_iter().map(|j| &ground[j]).any(|g| {
                            g.z.0 == g.z.1
                                && g.shape.size > (1.5 * size).max(6.0)
                                && (g.z.0 - z).abs() < 0.07
                                && meet([&g.shape], [p]).size > 0.5 * p.size
                        })
                    {
                        return None;
                    }
                    // what one sees of it from above. Not the floor slabs: their collision runs under and over the steps
                    let v = join(
                        &less(p, t.iter().filter(|q| q.0 > z + 0.05).map(|q| &q.1)).parts(0.02),
                    );
                    (!v.none()).then_some((*z, v))
                })
                .collect();
            if steps.is_empty() {
                return None;
            }
            let mut edges: Vec<(f64, f64, f64)> = vec![];
            for (i, (_, v)) in steps.iter().enumerate() {
                let span = |d: V2| {
                    v.points()
                        .map(|p| dot(p, d))
                        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x), a.1.max(x)))
                };
                let (f, s) = (span(u), span(n));
                for x in [Some(f.0), (i == steps.len() - 1).then_some(f.1)]
                    .into_iter()
                    .flatten()
                {
                    if edges.last().is_none_or(|e| x - e.0 > 0.15) {
                        edges.push((x, s.0, s.1))
                    }
                }
            }
            let at = |f: f64, s: f64| [u[0] * f + n[0] * s, u[1] * f + n[1] * s];
            let (a, b) = (edges[0], edges[edges.len() - 1]);
            Some(Flight {
                z: (t[0].0, t[last].0),
                low: t[0].1.clone(),
                top: t[last].1.clone(),
                steps,
                line: (b.0 - a.0 > 1.4).then(|| {
                    (
                        at(a.0 + 0.1, (a.1 + a.2) / 2.0),
                        at(b.0 - 0.1, (b.1 + b.2) / 2.0),
                    )
                }),
                edges: edges.iter().map(|e| (at(e.0, e.1), at(e.0, e.2))).collect(),
            })
        })
        .collect()
}
