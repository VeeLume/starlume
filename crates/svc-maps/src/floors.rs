//! Walked ground into areas and floors.
//!
//! - area: everything within 15 m of each other; a site of separate halls gets one map per hall
//! - floor: neighbours joined, smallest height difference first, unless one would lie over the other or their mean
//!   heights differ by more than 2.2 m; then the same without being neighbours
//! - left out: small floors with nothing to use that lead nowhere: a crate, a ledge
use crate::{
    geom::*,
    walk::{Piece, Seed},
};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

const APART: f64 = 15.0;
const LEVEL: f64 = 2.2;
const OVER: f64 = 1.5;
const CRUMB: f64 = 12.0;
const SMALL: f64 = 150.0;

/// Groups that know their size, their mean height and how much of each other group they lie over.
struct Sets {
    up: Vec<usize>,
    size: Vec<f64>,
    z: Vec<f64>,
    over: Vec<FxHashMap<usize, f64>>,
}
impl Sets {
    fn new(size: &[f64], z: &[f64]) -> Self {
        Sets {
            up: (0..size.len()).collect(),
            size: size.into(),
            z: z.into(),
            over: vec![FxHashMap::default(); size.len()],
        }
    }
    fn find(&mut self, mut i: usize) -> usize {
        while self.up[i] != i {
            self.up[i] = self.up[self.up[i]];
            i = self.up[i]
        }
        i
    }
    fn fits(&self, i: usize, j: usize) -> bool {
        self.over[i].get(&j).copied().unwrap_or(0.0)
            <= (0.03 * self.size[i].min(self.size[j])).max(0.4)
    }
    fn join(&mut self, i: usize, j: usize) -> usize {
        let (i, j) = if self.over[i].len() < self.over[j].len() {
            (j, i)
        } else {
            (i, j)
        };
        let t = self.size[i] + self.size[j];
        self.z[i] = (self.z[i] * self.size[i] + self.z[j] * self.size[j]) / t;
        self.size[i] = t;
        self.up[j] = i;
        for (k, v) in std::mem::take(&mut self.over[j]) {
            self.over[k].remove(&j);
            if k != i {
                *self.over[i].entry(k).or_default() += v;
                *self.over[k].entry(i).or_default() += v
            }
        }
        self.over[i].remove(&j);
        i
    }
}
pub struct Storey {
    pub area: usize,
    pub z: f64,
    pub pieces: Vec<usize>,
}

/// Areas by size, floors from the top.
pub fn floors(w: &[Piece], seeds: &[Seed]) -> Vec<Storey> {
    let z: Vec<f64> = w.iter().map(|p| (p.z.0 + p.z.1) / 2.0).collect();
    let size: Vec<f64> = w.iter().map(|p| p.full.size).collect();
    let tree = Tree::of(w.iter().map(|p| &p.full));
    // areas
    let mut a = Sets::new(&size, &z);
    let boxes: Vec<Vec<usize>> = w.par_iter().map(|p| tree.by(&p.full, APART)).collect();
    for (i, c) in boxes.iter().enumerate() {
        for &j in c.iter().filter(|j| **j > i) {
            let (p, q) = (a.find(i), a.find(j));
            if p != q && w[i].full.near(&w[j].full, APART) {
                a.join(p, q);
            }
        }
    }
    let place: Vec<usize> = (0..w.len()).map(|i| a.find(i)).collect();
    // floors
    let mut g = Sets::new(&size, &z);
    let over: Vec<Vec<(usize, f64)>> = w
        .par_iter()
        .enumerate()
        .map(|(i, p)| {
            tree.by(&p.full, 0.0)
                .into_iter()
                .filter(|&j| j > i && (z[i] - z[j]).abs() > OVER)
                .map(|j| (j, meet([&p.full], [&w[j].full]).size))
                .filter(|x| x.1 > 0.02)
                .collect()
        })
        .collect();
    for (i, o) in over.into_iter().enumerate() {
        for (j, x) in o {
            *g.over[i].entry(j).or_default() += x;
            *g.over[j].entry(i).or_default() += x
        }
    }
    let mut edges: Vec<(i64, f64, usize, usize)> = w
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.next.iter().filter(move |j| **j > i).map(move |&j| (i, j)))
        .map(|(i, j)| {
            (
                ((z[i] - z[j]).abs() * 10.0).round() as i64,
                -size[i].min(size[j]),
                i,
                j,
            )
        })
        .collect();
    edges.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then((a.2, a.3).cmp(&(b.2, b.3)))
    });
    for &(_, _, i, j) in &edges {
        let (i, j) = (g.find(i), g.find(j));
        if i != j && (g.z[i] - g.z[j]).abs() < LEVEL && g.fits(i, j) {
            g.join(i, j);
        }
    }
    // floors of one area that only a lift or a ladder joins
    let mut big: FxHashSet<usize>;
    loop {
        let mut r: Vec<usize> = (0..w.len())
            .filter(|&i| g.up[i] == i && g.size[i] >= CRUMB)
            .collect();
        r.sort_by(|a, b| g.z[*a].total_cmp(&g.z[*b]));
        let mut best: Option<(f64, usize, usize)> = None;
        for (x, &i) in r.iter().enumerate() {
            for &j in &r[x + 1..] {
                let d = g.z[j] - g.z[i];
                if d >= best.map_or(LEVEL, |b| b.0) {
                    break;
                }
                if place[i] == place[j] && g.fits(i, j) {
                    best = Some((d, i, j))
                }
            }
        }
        big = r.into_iter().collect();
        match best {
            Some((_, i, j)) => {
                g.join(i, j);
            }
            None => break,
        }
    }
    // crumbs go to the floor they touch
    for _ in 0..3 {
        for &(_, _, i, j) in &edges {
            let (i, j) = (g.find(i), g.find(j));
            if i != j && big.contains(&i) != big.contains(&j) && g.fits(i, j) {
                big.remove(&i);
                big.remove(&j);
                let r = g.join(i, j);
                big.insert(r);
            }
        }
    }
    let mut out: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
    for i in 0..w.len() {
        out.entry(g.find(i)).or_default().push(i)
    }
    let mut own = FxHashSet::default();
    for q in seeds {
        let p = [q.at[0], q.at[1]];
        for i in tree.at(p, p, 1.0) {
            if z[i] - 0.6 < q.at[2] && q.at[2] < z[i] + 2.2 && w[i].full.from(p) <= 1.0 {
                let r = g.find(i);
                own.insert(r);
            }
        }
    }
    let mut to: FxHashMap<usize, FxHashSet<usize>> = FxHashMap::default();
    for &(_, _, i, j) in &edges {
        let (i, j) = (g.find(i), g.find(j));
        if i != j && g.size[i] >= CRUMB && g.size[j] >= CRUMB {
            to.entry(i).or_default().insert(j);
            to.entry(j).or_default().insert(i);
        }
    }
    out.retain(|i, _| {
        g.size[*i] >= CRUMB
            && (own.contains(i) || g.size[*i] >= SMALL || to.get(i).is_some_and(|t| t.len() > 1))
    });
    let mut sum: FxHashMap<usize, f64> = FxHashMap::default();
    for i in out.keys() {
        *sum.entry(place[*i]).or_default() += g.size[*i]
    }
    let mut order: Vec<usize> = sum.keys().copied().collect();
    order.sort_by(|a, b| sum[b].total_cmp(&sum[a]).then(a.cmp(b)));
    let mut r: Vec<Storey> = out
        .into_iter()
        .map(|(i, pieces)| Storey {
            area: order.iter().position(|p| *p == place[i]).unwrap(),
            z: g.z[i],
            pieces,
        })
        .collect();
    r.sort_by(|a, b| a.area.cmp(&b.area).then(b.z.total_cmp(&a.z)));
    r
}
