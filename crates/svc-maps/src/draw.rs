//! One floor as one draws it: ground by height, walls, what stands on it, stairs, doors, names and places.
use crate::{
    floors::Storey,
    geom::*,
    model::{self, PlaceKind, ThingKind as Kind},
    places::*,
    site::*,
    walk::{Piece, Walk},
};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// walls are cut this high above the floor
const CUT: f64 = 1.3;
/// a slab, not a thing that stands on the floor
const LARGE: f64 = 120.0;

pub struct Thing {
    pub kind: Kind,
    pub shape: Area,
}
pub struct Stairs {
    pub z: (f64, f64),
    pub steps: Vec<(f64, Area)>,
    pub edges: Vec<(V2, V2)>,
    pub line: Option<(V2, V2)>,
}
pub struct Opening {
    pub door: Door,
    pub line: (V2, V2),
}
pub struct Name {
    pub text: &'static str,
    pub at: V2,
    pub size: f64,
}
pub struct Floor {
    pub area: usize,
    pub z: f64,
    pub ground: Area,
    pub levels: Vec<(f64, Area)>,
    pub wall: Area,
    pub things: Vec<Thing>,
    pub stairs: Vec<Stairs>,
    pub doors: Vec<Opening>,
    pub names: Vec<Name>,
    pub places: Vec<Place>,
}

pub fn draw(s: &Site, w: &Walk, pieces: &[Piece], storey: &Storey) -> Floor {
    let got: Vec<&Piece> = storey.pieces.iter().map(|i| &pieces[*i]).collect();
    let mid = |p: &Piece| (p.z.0 + p.z.1) / 2.0;
    let mut by: BTreeMap<i32, Vec<&Area>> = BTreeMap::new();
    for p in &got {
        by.entry((mid(p) * 4.0).round() as i32)
            .or_default()
            .push(&p.full)
    }
    // per height band: walls cut 1.3 m up, and lower things that stand there
    type Cut = (usize, bool, Area);
    let tiles: Vec<(f64, Area)> = by
        .par_iter()
        .flat_map_iter(|(k, p)| {
            Tiles::new(&join(p.iter().copied()))
                .parts
                .into_iter()
                .map(|t| (*k as f64 / 4.0, t))
        })
        .collect();
    type Tile = (Vec<Area>, Vec<(Cut, Area)>);
    let cut: Vec<Tile> = tiles
        .into_par_iter()
        .map(|(z, a)| {
            let (reach, touch) = (a.grow(1.2, true), a.grow(0.05, false));
            let cuts: Vec<Cut> = s
                .tree
                .by(&reach, 0.0)
                .into_iter()
                .filter_map(|i| {
                    let (x, kind) = (&s.solids[i], s.kind(i));
                    let (lo, hi) = (x.lo[2], x.hi[2]);
                    if w.tread[i]
                        || w.slope[i]
                        || hi < z + 0.35
                        || lo > z + CUT
                        || kind == Kind::Ceiling && lo > z + 0.5
                    {
                        return None;
                    }
                    let tall = hi > z + 2.0
                        && lo < z + CUT
                        && !matches!(kind, Kind::Prop | Kind::Ceiling)
                        && (kind != Kind::Rubble || hi - lo > 2.5);
                    if tall {
                        let c = s.cut(i, ((z + CUT) * 4.0).round() / 4.0)?;
                        return c.near(&reach, 0.0).then_some((i, true, c));
                    }
                    if lo >= z + 0.9 {
                        return None;
                    }
                    let at = ((lo.max(z + 0.2) + hi.min(z + 1.3)) * 2.0).round() / 4.0;
                    let c = s.cut(i, at).unwrap_or_else(|| s.hull(i));
                    c.near(&touch, 0.0).then_some((i, false, c))
                })
                .collect();
            let (tall, low): (Vec<Cut>, Vec<Cut>) = cuts.into_iter().partition(|c| c.1);
            // no farther out than the walls: some blocks reach far behind them
            let low: Vec<(Cut, Area)> = low
                .into_iter()
                .map(|c| {
                    let near = if c.2.size > 6.0 {
                        meet([&c.2], [&reach])
                    } else {
                        c.2.clone()
                    };
                    (c, near)
                })
                .collect();
            let mut wall = vec![meet(tall.iter().map(|c| &c.2), [&reach])];
            wall.extend(
                w.bars
                    .iter()
                    .filter(|(b, q)| (b - z).abs() < 1.2 && a.near(q, 0.6))
                    .map(|b| b.1.clone()),
            );
            (wall, low)
        })
        .collect();
    let mut low: BTreeMap<usize, (usize, Vec<Area>, Vec<Area>)> = BTreeMap::new();
    let mut wall: Vec<Area> = vec![];
    for (w, l) in cut {
        wall.extend(w);
        for ((i, _, whole), near) in l {
            let e = low
                .entry(s.solids[i].brush)
                .or_insert((s.solids[i].geometry, vec![], vec![]));
            e.1.push(near);
            e.2.push(whole);
        }
    }
    let wall = join(&join(&wall).grow(0.04, true).grow(-0.04, true).parts(0.02));
    let walls = wall.clone().parts(0.0);
    let tree = Tree::of(walls.iter());
    let bare = |p: &Area| less(p, tree.by(p, 0.0).into_iter().map(|i| &walls[i]));
    let things: Vec<Thing> = low
        .into_par_iter()
        .filter_map(|(_, (geometry, c, whole))| {
            if whole.iter().map(|w| w.size).sum::<f64>() > LARGE && join(&whole).size > LARGE {
                return None;
            }
            let p = join(
                &join(&bare(&join(&c)).parts(0.03))
                    .filled(f64::MAX)
                    .parts(0.0),
            )
            .simple(0.05);
            (p.size > 0.3).then(|| Thing {
                kind: s.kind[geometry],
                shape: p,
            })
        })
        .collect();

    // pockets nobody can stand in, behind crates or in corners, are floor all the same
    let full = join(got.iter().map(|p| &p.full));
    let slab: Vec<Area> = got
        .par_iter()
        .filter_map(|p| {
            p.on.map(|g| meet([&p.full.grow(1.5, false)], [&w.ground[g].shape]))
        })
        .collect();
    let tiled = Tiles::new(&full);
    let pockets: Vec<Area> = less(&join(&slab), [&wall, &full])
        .parts(0.01)
        .into_par_iter()
        .filter(|p| p.size < 6.0 && tiled.near(p, 0.05))
        .collect();
    let gr = join(pockets.iter().chain([&full]));
    // what stands on the floor is drawn on it, so its footprint is floor too
    let tiled = Tiles::new(&gr);
    let on: Vec<&Area> = things
        .par_iter()
        .map(|t| &t.shape)
        .filter(|p| p.size < 60.0 && tiled.near(p, 0.0))
        .collect();
    let gr = less(&join(on.into_iter().chain([&gr])), [&wall]);
    let gr = less(
        &join(&gr.grow(0.12, true).grow(-0.12, true).parts(1.5)).filled(0.6),
        [&wall],
    );
    // a flight belongs to the floor it starts on and to the one it leads to
    let stairs: Vec<Stairs> = w
        .flights
        .par_iter()
        .filter(|f| {
            f.ends().into_iter().any(|(z, e)| {
                got.iter()
                    .any(|p| (mid(p) - z).abs() < 0.6 && p.full.near(e, 0.8))
            })
        })
        .map(|f| Stairs {
            z: f.z,
            line: f.line,
            steps: f.steps.iter().map(|(z, v)| (*z, bare(v))).collect(),
            edges: f
                .edges
                .iter()
                .flat_map(|&(a, b)| {
                    Area::open(
                        a,
                        b,
                        &tree
                            .at(
                                [a[0].min(b[0]), a[1].min(b[1])],
                                [a[0].max(b[0]), a[1].max(b[1])],
                                0.0,
                            )
                            .into_iter()
                            .map(|i| &walls[i])
                            .collect::<Vec<_>>(),
                    )
                })
                .collect(),
        })
        .collect();
    let gr = less(
        &join(
            stairs
                .iter()
                .flat_map(|f| f.steps.iter().map(|s| &s.1))
                .chain([&gr]),
        ),
        [&wall],
    );
    // the same floor by height, so that a sunken centre or a raised platform shows; what is left over goes to its neighbour
    let mut by: BTreeMap<i32, Vec<&Area>> = BTreeMap::new();
    for p in &got {
        by.entry(((p.z.0 + p.z.1) * 2.0).round() as i32)
            .or_default()
            .push(&p.full)
    }
    let mut levels: Vec<(f64, Area)> = by
        .into_iter()
        .map(|(k, p)| (k as f64 / 4.0, meet(p, [&gr])))
        .collect();
    let mut more: Vec<Vec<Area>> = vec![vec![]; levels.len()];
    let tiled: Vec<Tiles> = levels.par_iter().map(|l| Tiles::new(&l.1)).collect();
    let next: Vec<(Option<usize>, Area)> = less(&gr, levels.iter().map(|l| &l.1))
        .parts(0.005)
        .into_par_iter()
        .map(|p| {
            let q = p.grow(0.06, false);
            let share = tiled
                .iter()
                .map(|t| t.over(&q))
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(&b.1));
            (share.filter(|s| s.1 > 0.0).map(|s| s.0), p)
        })
        .collect();
    for (i, p) in next {
        if let Some(i) = i {
            more[i].push(p)
        }
    }
    for (l, m) in levels.iter_mut().zip(more) {
        if !m.is_empty() {
            l.1 = join(m.iter().chain([&l.1]))
        }
    }
    levels.retain(|l| !l.1.none());
    Floor {
        area: storey.area,
        z: storey.z,
        ground: gr,
        levels,
        wall,
        things,
        stairs,
        doors: vec![],
        names: vec![],
        places: vec![],
    }
}

/// The floor under a point: the nearest level that lies a little below it.
fn under(f: &[Floor], p: V3, far: f64, down: f64, up: f64) -> Option<usize> {
    f.iter()
        .enumerate()
        .flat_map(|(i, f)| f.levels.iter().map(move |l| (i, l)))
        .filter(|(_, l)| -up < p[2] - l.0 && p[2] - l.0 < down)
        .filter(|(_, l)| {
            let (a, b) = l.1.bounds();
            (0..2).all(|k| a[k] - far <= p[k] && p[k] <= b[k] + far)
        })
        .map(|(i, l)| (l.1.from(flat(p)), (p[2] - l.0).abs(), i))
        .filter(|x| x.0 <= far)
        .map(|(d, h, i)| (d + h * 0.4, i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|b| b.1)
}

/// Fills in the doors, names and places of every floor; returns what found no floor.
pub fn furnish(f: &mut [Floor], p: &Places) -> Vec<String> {
    let mut lost = vec![];
    let walls: Vec<(Vec<Area>, Tree)> = f
        .iter()
        .map(|f| {
            let w = f.wall.clone().parts(0.0);
            let t = Tree::of(w.iter());
            (w, t)
        })
        .collect();
    let at: Vec<Option<usize>> = p
        .doors
        .par_iter()
        .map(|d| under(f, [d.at[0], d.at[1], d.z + 0.2], 2.5, 2.8, 0.7))
        .collect();
    for (d, i) in p.doors.iter().zip(at) {
        let Some(i) = i else {
            lost.push(format!(
                "door {} {:.0} {:.0} {:.1}",
                d.name, d.at[0], d.at[1], d.z
            ));
            continue;
        };
        let (w, t) = &walls[i];
        let opening = |l: f64| {
            let (a, b) = (along(d.at, d.u, -l / 2.0), along(d.at, d.u, l / 2.0));
            let near: Vec<&Area> = t
                .at(
                    [a[0].min(b[0]), a[1].min(b[1])],
                    [a[0].max(b[0]), a[1].max(b[1])],
                    0.0,
                )
                .into_iter()
                .map(|i| &w[i])
                .collect();
            let key = |g: &(V2, V2)| to_edge(d.at, g.0, g.1).0 - 0.01 * len(sub(g.1, g.0));
            Area::open(a, b, &near)
                .into_iter()
                .filter(|g| len(sub(g.1, g.0)) > 0.5)
                .min_by(|p, q| key(p).total_cmp(&key(q)))
                .unwrap_or((a, b))
        };
        // a door whose model is not known is as wide as the opening it stands in
        let wide = opening(16.0);
        let line = if !d.known && (0.7..14.0).contains(&len(sub(wide.1, wide.0))) {
            wide
        } else {
            opening(d.width)
        };
        f[i].doors.push(Opening {
            door: d.clone(),
            line,
        });
    }
    let places = p.distinct();
    let at: Vec<Option<usize>> = places
        .par_iter()
        .map(|q| {
            under(f, q.at, 2.5, 2.8, 0.7).or_else(|| {
                if matches!(q.kind, PlaceKind::Repair | PlaceKind::Ladder) {
                    None
                } else {
                    under(f, q.at, 1.0, 10.0, 0.0)
                }
            })
        })
        .collect();
    for (q, i) in places.into_iter().zip(at) {
        match i {
            Some(i) => f[i].places.push(q),
            None => lost.push(format!(
                "{} {:.0} {:.0} {:.1}",
                q.name, q.at[0], q.at[1], q.at[2]
            )),
        }
    }
    f.par_iter_mut().for_each(|f| {
        let mut by: BTreeMap<&'static str, BTreeMap<usize, Vec<Area>>> = BTreeMap::new();
        for r in &p.rooms {
            for (z, g) in &f.levels {
                if r.z.0 - 0.7 <= *z && *z < r.z.1 - 1.0 && g.near(&r.shape, 0.0) {
                    let c = meet([g], [&r.shape]);
                    if c.size > 1.0 {
                        by.entry(r.name)
                            .or_default()
                            .entry(r.container)
                            .or_default()
                            .push(c)
                    }
                }
            }
        }
        for (text, p) in by {
            // one name per module, and modules of one kind side by side are one room
            let mut sets: Vec<Area> = vec![];
            for a in p.values() {
                let a = join(a);
                let (near, far): (Vec<Area>, Vec<Area>) =
                    sets.into_iter().partition(|q| q.near(&a, 2.5));
                sets = far;
                sets.push(join(near.iter().chain([&a])));
            }
            for a in sets {
                let size = a.size;
                let Some(room) = a
                    .grow(0.2, false)
                    .parts(0.0)
                    .into_iter()
                    .max_by(|a, b| a.size.total_cmp(&b.size))
                else {
                    continue;
                };
                if size >= 14.0 {
                    f.names.push(Name {
                        text,
                        at: room.widest(),
                        size,
                    })
                }
            }
        }
    });
    // a room is named where a real part of it lies, not on the crumbs it leaves on other floors
    let mut most: BTreeMap<&str, f64> = BTreeMap::new();
    for n in f.iter().flat_map(|f| &f.names) {
        let m = most.entry(n.text).or_default();
        *m = m.max(n.size)
    }
    for f in f.iter_mut() {
        f.names.retain(|n| n.size >= 0.1 * most[n.text])
    }
    lost
}

/// Whole centimetres.
fn cm(p: V2) -> [i32; 2] {
    p.map(|x| (x * 100.0).round() as i32)
}
fn line(l: (V2, V2)) -> model::Line {
    [cm(l.0), cm(l.1)]
}
fn shape(a: &Area) -> model::Shape {
    a.shapes
        .iter()
        .filter_map(|s| {
            // an outline thinner than a centimetre is gone after rounding
            let mut rings = s.iter().map(|r| {
                let mut r: model::Outline = r.iter().map(|p| cm(m(*p))).collect();
                r.dedup();
                if r.len() > 1 && r[0] == r[r.len() - 1] {
                    r.pop();
                }
                r
            });
            let outer = rings.next().filter(|r| r.len() > 2)?;
            Some(
                std::iter::once(outer)
                    .chain(rings.filter(|r| r.len() > 2))
                    .collect(),
            )
        })
        .collect()
}
fn levels(l: &[(f64, Area)]) -> Vec<model::Level> {
    l.iter()
        .map(|(z, a)| model::Level {
            z: *z as f32,
            shape: shape(a),
        })
        .collect()
}

impl Floor {
    /// As it is saved and drawn.
    pub fn finish(&self) -> model::Floor {
        model::Floor {
            part: self.area as u32,
            z: self.z as f32,
            ground: shape(&self.ground),
            levels: levels(&self.levels),
            walls: shape(&self.wall),
            things: self
                .things
                .iter()
                .map(|t| model::Thing {
                    kind: t.kind,
                    shape: shape(&t.shape),
                })
                .collect(),
            stairs: self
                .stairs
                .iter()
                .map(|q| model::Stairs {
                    bottom: q.z.0 as f32,
                    top: q.z.1 as f32,
                    steps: levels(&q.steps),
                    edges: q.edges.iter().map(|e| line(*e)).collect(),
                    way: q.line.map(line),
                })
                .collect(),
            doors: self
                .doors
                .iter()
                .map(|d| model::Door {
                    z: d.door.z as f32,
                    line: line(d.line),
                    needs: d.door.need,
                })
                .collect(),
            rooms: self
                .names
                .iter()
                .map(|n| model::Room {
                    name: n.text.into(),
                    at: cm(n.at),
                    size: n.size as f32,
                })
                .collect(),
            places: self
                .places
                .iter()
                .map(|p| model::Place {
                    kind: p.kind,
                    name: p.name.into(),
                    at: cm([p.at[0], p.at[1]]),
                    z: p.at[2] as f32,
                })
                .collect(),
        }
    }
}
