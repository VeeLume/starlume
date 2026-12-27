//! What a place looks like from outside: the parts one can see from around
//! it, few enough to draw all at once, where one lands and which floor plans
//! lie where.
//!
//! A station is tens of thousands of parts, most of them rooms nobody sees
//! from space. Each part that is large enough is drawn into a picture from
//! every side ([`seen`]); those that are in front in none of them are left
//! out. Nothing is tuned per place.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::{Context, anyhow};
use rayon::prelude::*;
use sc_holotable::asset::{AssetSource, Guid, Material, MeshGeometry, object_container::Socpak};
use sc_holotable::locations::{
    InteriorEntity, InteriorRoot, LocationInterior, ObjectContainers, Transform,
};
use serde::{Deserialize, Serialize};

use crate::sites::{self, Source};

type V = [f64; 3];

/// Raise it when an outside would come out different, like
/// [`MAP_REV`](crate::MAP_REV).
pub const OUTSIDE_REV: u32 = 1;

/// A smaller part than this, corner to corner (m), is lost at a station's
/// size.
const LEAST: f64 = 3.0;
/// What lies farther out (m) are the surroundings, not the place.
const REACH: f64 = 13_000.0;
/// The game's own detail level the shapes are read at: about an eighth of
/// the triangles, and hangars still look like hangars.
const LEVEL: u8 = 2;
/// How many pixels a side the pictures have that a part must show up in.
const SIDE: usize = 1600;

/// Stations whose star map entry is no station in the game files: an asteroid
/// field without them, or nothing at all. How their names start.
pub(crate) const NOWHERE: &[&str] = &["QV Breaker Station", "Transit Point Glaciem"];
/// Sheets kilometers wide with a gas cloud painted on.
const PAINTED: &str = "/space/2d/";
/// Where a station's own guards land, nobody else.
const GUARDS: &str = "/secdock_";

/// A place from outside, in its own frame: metres, z up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Outside {
    pub shapes: Vec<OutsideShape>,
    pub spots: Vec<OutsideSpot>,
    /// The middle of most of it, and how far it reaches from there: the view
    /// it opens with.
    pub middle: [f32; 3],
    pub radius: f32,
    /// Little endian, one after the other: every shape's triangles (`u32`,
    /// counted from the shape's first corner), where its parts stand (3 x 4
    /// row-major, `f32`), and its corners (3 `u16`, in 1/65535 of its box).
    pub data: Vec<u8>,
}

/// One shape and what of [`Outside::data`] is its own, as first and count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideShape {
    pub indices: [u32; 2],
    pub parts: [u32; 2],
    pub corners: [u32; 2],
    /// The box its corners are measured in.
    pub low: [f32; 3],
    pub size: [f32; 3],
}

/// Somewhere to go at a place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OutsideSpot {
    pub kind: SpotKind,
    /// Of a hangar or pad, where the game's files say it.
    pub size: Option<SpotSize>,
    /// The floor plan ([`crate::MapSite::id`]) that lies here.
    pub map: Option<String>,
    pub at: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum SpotKind {
    Hangar,
    Pad,
    Docking,
    /// Where a floor plan lies.
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum SpotSize {
    Small,
    Medium,
    Large,
    Xl,
}

/// The outside of the place a star map entry stands for. `maps` are the
/// floor plans it has. Blocking for some seconds, on half the processor's
/// cores: the game may be running.
pub fn build_outside(
    assets: &AssetSource,
    entry: &str,
    maps: &[String],
) -> anyhow::Result<Outside> {
    let guid = (entry.parse::<Guid>()).map_err(|e| anyhow!("{entry} is no GUID: {e}"))?;
    crate::on_half_the_cores(|| {
        let graph = ObjectContainers::systems(assets, 1).context("reading the star systems")?;
        let roots = (graph.placements_of(guid).iter())
            .map(|id| graph.interior_roots(*id))
            .max_by_key(Vec::len)
            .filter(|roots| !roots.is_empty())
            .with_context(|| format!("{entry} stands nowhere in this build"))?;
        drop(graph);
        assemble(assets, &roots, maps)
    })?
}

fn assemble(
    assets: &AssetSource,
    roots: &[InteriorRoot],
    maps: &[String],
) -> anyhow::Result<Outside> {
    let site = LocationInterior::read(assets, roots, REACH).context("reading the place")?;
    let (solids, parts) = parts_of(&site, assets);
    let keep = seen(&parts, &solids);
    let kept: Vec<&(usize, Transform)> = (parts.iter().zip(keep))
        .filter_map(|(p, k)| k.then_some(p))
        .collect();
    if kept.is_empty() {
        return Err(anyhow!("the game files have nothing to see here"));
    }
    let (middle, radius) = most_of(&kept, &solids);
    let mut out = Outside {
        spots: spots_of(&site, maps),
        middle,
        radius,
        ..Outside::default()
    };
    pack(&mut out, &kept, &solids);
    tracing::debug!(
        parts = site.brushes.len(),
        kept = kept.len(),
        shapes = out.shapes.len(),
        spots = out.spots.len(),
        bytes = out.data.len(),
        "read a place from outside"
    );
    Ok(out)
}

/// Every large enough part, as its solid (an index) and where it stands.
fn parts_of(
    site: &LocationInterior,
    assets: &AssetSource,
) -> (Vec<Option<Solid>>, Vec<(usize, Transform)>) {
    let materials = Materials::default();
    let mut solids: Vec<Option<Solid>> = (site.geometry.par_iter())
        .map(|g| {
            if g.packed_in.is_some() {
                None
            } else {
                solid(assets, &g.path, &materials)
            }
        })
        .collect();
    let mut packs: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, g) in site.geometry.iter().enumerate() {
        if let Some(pack) = &g.packed_in {
            packs.entry(pack).or_default().push(i);
        }
    }
    let packed: Vec<(usize, Option<Solid>)> = (packs.into_par_iter())
        .flat_map_iter(|(pack, files)| {
            let mut pack = Pack::open(assets, pack);
            (files.into_iter())
                .map(|i| {
                    let path = &site.geometry[i].path;
                    let mesh = pack.as_mut().and_then(|p| p.mesh(path));
                    let solid = mesh.and_then(|g| {
                        let turned = turned(&g);
                        Solid::new(g, turned, path, assets, &materials)
                    });
                    (i, solid)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    for (i, s) in packed {
        solids[i] = s;
    }
    // What moves (a station's turning rings) is an entity with a file of its
    // own. Doors stay out: an open hangar shows where to fly in.
    let mut files: HashMap<String, usize> = HashMap::new();
    let mut moving: Vec<(usize, Transform)> = vec![];
    for e in &site.entities {
        let Some(path) = &e.geometry else { continue };
        if e.class_name.contains("Door") || e.class_name.contains("Gate") {
            continue;
        }
        let new = solids.len() + files.len();
        let at = *files
            .entry(path.to_ascii_lowercase().replace('\\', "/"))
            .or_insert(new);
        moving.push((at, e.transform));
    }
    let mut files: Vec<(String, usize)> = files.into_iter().collect();
    files.sort_unstable_by_key(|f| f.1);
    solids.par_extend(
        files
            .par_iter()
            .map(|(path, _)| solid(assets, path, &materials)),
    );

    let parts = (site.brushes.iter())
        .map(|b| (b.geometry, b.transform))
        .chain(moving)
        .filter(|(g, m)| {
            let near = m.iter().map(|r| r[3] * r[3]).sum::<f64>() < REACH * REACH;
            near && solids[*g].as_ref().is_some_and(|s| s.across(m) >= LEAST)
        })
        .collect();
    (solids, parts)
}

fn spots_of(site: &LocationInterior, maps: &[String]) -> Vec<OutsideSpot> {
    let guards = below(site, |s| s.contains(GUARDS));
    let mut out: Vec<OutsideSpot> = (site.entities.iter())
        .filter(|e| !guards[e.container])
        .filter_map(landing)
        .collect();
    for map in maps {
        let Some(Source::Interior(path)) = sites::site(map).map(|s| s.from) else {
            continue;
        };
        let inside = below(site, |s| s.trim_end_matches(".socpak").ends_with(path));
        let at: Vec<V> = (site.brushes.iter())
            .filter(|b| inside[b.container])
            .map(|b| [b.transform[0][3], b.transform[1][3], b.transform[2][3]])
            .collect();
        if at.is_empty() {
            continue;
        }
        let n = at.len() as f64;
        let mid = std::array::from_fn(|k| (at.iter().map(|p| p[k]).sum::<f64>() / n) as f32);
        out.push(OutsideSpot {
            kind: SpotKind::Inside,
            size: None,
            map: Some(map.clone()),
            at: mid,
        });
    }
    out
}

/// Of every container, whether it is or lies in one whose file `is` says yes
/// to.
fn below(site: &LocationInterior, is: impl Fn(&str) -> bool) -> Vec<bool> {
    let own = |c: usize| {
        std::iter::successors(Some(c), |&c| site.containers[c].parent)
            .any(|c| site.containers[c].socpak.as_deref().is_some_and(&is))
    };
    (0..site.containers.len()).map(own).collect()
}

/// A hangar, pad or docking port, by the class its maker gave it. How large
/// it is only stands in names: `InstancedHangarGateway_Pyro_XLTop_RestStop`,
/// `LandingArea_Pad_SmlB`.
fn landing(e: &InteriorEntity) -> Option<OutsideSpot> {
    let class = e.class_name.as_str();
    let named = |sizes: [(&str, SpotSize); 4], of: &str| {
        sizes.into_iter().find(|(n, _)| of.contains(n)).map(|s| s.1)
    };
    use SpotSize::{Large, Medium, Small, Xl};
    let (kind, size) = if class.starts_with("InstancedHangarGateway") {
        (
            SpotKind::Hangar,
            named(
                [
                    ("_XL", Xl),
                    ("_Large", Large),
                    ("_Medium", Medium),
                    ("_Small", Small),
                ],
                class,
            ),
        )
    } else if class == "LandingArea" {
        (
            SpotKind::Pad,
            named(
                [
                    ("Pad_XL", Xl),
                    ("Pad_L", Large),
                    ("Pad_Med", Medium),
                    ("Pad_Sm", Small),
                ],
                &e.name,
            ),
        )
    } else if class == "Station_DockingTube" {
        (SpotKind::Docking, None)
    } else {
        return None;
    };
    Some(OutsideSpot {
        kind,
        size,
        map: None,
        at: std::array::from_fn(|i| e.transform[i][3] as f32),
    })
}

/// The middle and the reach of what most of a place's bulk lies in: single
/// lamps and pipes go on for kilometres.
fn most_of(parts: &[&(usize, Transform)], solids: &[Option<Solid>]) -> ([f32; 3], f32) {
    let bulk: Vec<(V, f64)> = (parts.iter())
        .map(|(g, m)| {
            let s = solids[*g].as_ref().unwrap();
            let mid: V = std::array::from_fn(|k| f64::from(s.low[k] + s.high[k]) / 2.0);
            (put(m, mid), s.across(m))
        })
        .collect();
    let all: f64 = bulk.iter().map(|b| b.1).sum();
    let ends: [[f64; 2]; 3] = std::array::from_fn(|k| {
        let mut l: Vec<(f64, f64)> = bulk.iter().map(|(p, w)| (p[k], *w)).collect();
        l.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let at = |share: f64| {
            let mut sum = 0.0;
            (l.iter())
                .find(|(_, w)| {
                    sum += w;
                    sum >= share * all
                })
                .or(l.last())
                .map_or(0.0, |x| x.0)
        };
        [at(0.03), at(0.97)]
    });
    let half = ends.map(|[a, b]| (b - a) / 2.0);
    (
        ends.map(|[a, b]| ((a + b) / 2.0) as f32),
        (dot(half, half).sqrt() as f32).max(50.0),
    )
}

/// Each shape once, its parts beside each other.
fn pack(out: &mut Outside, parts: &[&(usize, Transform)], solids: &[Option<Solid>]) {
    let mut by: Vec<Vec<&Transform>> = vec![vec![]; solids.len()];
    for (g, m) in parts {
        by[*g].push(m);
    }
    let (mut indices, mut at, mut corners) = (vec![], vec![], vec![]);
    let mut n = [0u32; 3];
    for (s, m) in solids.iter().zip(&by).filter(|(_, m)| !m.is_empty()) {
        let s = s.as_ref().unwrap();
        let size: [f32; 3] = std::array::from_fn(|k| s.high[k] - s.low[k]);
        let count = [
            s.indices.len() as u32,
            m.len() as u32,
            s.corners.len() as u32,
        ];
        out.shapes.push(OutsideShape {
            indices: [n[0], count[0]],
            parts: [n[1], count[1]],
            corners: [n[2], count[2]],
            low: s.low,
            size,
        });
        n = std::array::from_fn(|k| n[k] + count[k]);
        indices.extend(s.indices.iter().flat_map(|i| i.to_le_bytes()));
        at.extend(
            m.iter()
                .flat_map(|m| m.iter().flatten())
                .flat_map(|x| (*x as f32).to_le_bytes()),
        );
        corners.extend(
            s.corners
                .iter()
                .flat_map(|p| {
                    let share = |k: usize| {
                        if size[k] > 0.0 {
                            (p[k] - s.low[k]) / size[k]
                        } else {
                            0.0
                        }
                    };
                    [0, 1, 2].map(|k| (share(k) * 65535.0).round() as u16)
                })
                .flat_map(u16::to_le_bytes),
        );
    }
    out.data = [indices, at, corners].concat();
}

// ── Shapes ─────────────────────────────────────────────────────────────────

fn put(m: &Transform, p: V) -> V {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}
fn compose(a: &Transform, b: &Transform) -> Transform {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let turned: f64 = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            turned + if j == 3 { a[i][3] } else { 0.0 }
        })
    })
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// For each `.mtl`, which of its materials one cannot see through.
#[derive(Default)]
struct Materials(Mutex<HashMap<String, Arc<Vec<bool>>>>);
impl Materials {
    fn solid(&self, assets: &AssetSource, path: &str) -> Arc<Vec<bool>> {
        if let Some(m) = self.0.lock().unwrap().get(path) {
            return Arc::clone(m);
        }
        let list = Material::read(assets, path).map_or(vec![], |m| {
            (m.submaterials.iter())
                .map(|s| {
                    let shader = s.shader.to_ascii_lowercase();
                    let thin = ["nodraw", "decal", "fog"]
                        .iter()
                        .any(|t| shader.contains(t));
                    !(thin || s.name.starts_with('$') || s.opacity < 0.5)
                })
                .collect()
        });
        let list = Arc::new(list);
        self.0
            .lock()
            .unwrap()
            .insert(path.to_owned(), Arc::clone(&list));
        list
    }
}

/// The geometry files a socpak brings itself.
struct Pack {
    zip: Socpak,
    names: HashMap<String, usize>,
}
impl Pack {
    fn open(assets: &AssetSource, path: &str) -> Option<Self> {
        let bytes = assets
            .try_read(&format!("Data\\{}", path.replace('/', "\\")))
            .ok()??;
        let zip = Socpak::open(bytes).ok()?;
        let names = (0..zip.len())
            .filter_map(|i| Some((zip.name(i)?.replace('\\', "/").to_ascii_lowercase(), i)))
            .collect();
        Some(Self { zip, names })
    }
    fn mesh(&mut self, path: &str) -> Option<MeshGeometry> {
        // A brush names it by where it would lie in the archive.
        let find = |n: &str| {
            (self.names.iter())
                .find(|(k, _)| n.ends_with(k.as_str()))
                .map(|x| *x.1)
        };
        let (own, streams) = (find(path)?, find(&format!("{path}m")));
        let own = self.zip.read(own).ok()?;
        let streams = streams.and_then(|i| self.zip.read(i).ok());
        MeshGeometry::parse(&own, streams.as_deref()).ok()
    }
}

/// Where a node of a file stands. The list does not have parents first.
fn placed(g: &MeshGeometry, node: usize) -> Transform {
    let mut at = g.nodes[node].transform.map(|r| r.map(f64::from));
    let mut up = g.nodes[node].parent;
    for _ in 0..g.nodes.len() {
        let Some(n) = up.and_then(|n| g.nodes.get(n)) else {
            break;
        };
        at = compose(&n.transform.map(|r| r.map(f64::from)), &at);
        up = n.parent;
    }
    at
}

/// Whether the shapes of a file are moved by its nodes. The game does so where
/// several nodes have one; a file with a single one is drawn as it is, and
/// what its node says (many are lying down in there) does not count. Measured
/// against the collision shapes of two stations.
fn turned(g: &MeshGeometry) -> bool {
    g.submeshes.iter().any(|s| s.node != g.submeshes[0].node)
}
fn solid(assets: &AssetSource, path: &str, materials: &Materials) -> Option<Solid> {
    let g = MeshGeometry::read_shape_level(assets, path, LEVEL).ok()?;
    let moves = |t: &[[f32; 4]; 3]| {
        (0..3).any(|i| (0..4).any(|j| (t[i][j] - f32::from(i == j)).abs() > 1e-4))
    };
    // A coarser level can have lost the shapes of the other nodes.
    let lost = g.level > 0 && g.nodes.len() > 1 && g.nodes.iter().any(|n| moves(&n.transform));
    let turned = turned(&g) || (lost && turned(&MeshGeometry::read_shape(assets, path).ok()?));
    Solid::new(g, turned, path, assets, materials)
}

/// What of a geometry file one cannot see through, in the file's own frame.
struct Solid {
    corners: Vec<[f32; 3]>,
    indices: Vec<u32>,
    low: [f32; 3],
    high: [f32; 3],
}
impl Solid {
    fn new(
        g: MeshGeometry,
        turned: bool,
        path: &str,
        assets: &AssetSource,
        materials: &Materials,
    ) -> Option<Self> {
        if path.to_ascii_lowercase().contains(PAINTED) {
            return None;
        }
        let known =
            (g.material_path(path)).map(|m| materials.solid(assets, &m.to_ascii_lowercase()));
        let at: Vec<Transform> = if turned {
            (0..g.nodes.len()).map(|n| placed(&g, n)).collect()
        } else {
            vec![]
        };
        let mut out = Solid {
            corners: vec![],
            indices: vec![],
            low: [f32::MAX; 3],
            high: [f32::MIN; 3],
        };
        let mut new: HashMap<(u32, usize), u32> = HashMap::new();
        for s in &g.submeshes {
            let solid = known.as_ref().and_then(|m| m.get(s.material as usize));
            if solid == Some(&false) {
                continue;
            }
            let node = s.node.unwrap_or(usize::MAX);
            let range = s.first_index as usize..(s.first_index + s.index_count) as usize;
            for t in g.indices.get(range).unwrap_or(&[]).as_chunks::<3>().0 {
                if t.iter().any(|&v| v as usize >= g.positions.len()) {
                    continue;
                }
                for &v in t {
                    let k = *new.entry((v, node)).or_insert_with(|| {
                        let p = g.positions[v as usize];
                        out.corners.push(
                            at.get(node)
                                .map_or(p, |m| put(m, p.map(f64::from)).map(|x| x as f32)),
                        );
                        out.corners.len() as u32 - 1
                    });
                    out.indices.push(k);
                }
            }
        }
        for p in &out.corners {
            for k in 0..3 {
                out.low[k] = out.low[k].min(p[k]);
                out.high[k] = out.high[k].max(p[k]);
            }
        }
        let whole = out.corners.iter().flatten().all(|x| x.is_finite());
        (whole && !out.indices.is_empty()).then_some(out)
    }
    /// Its box corner to corner, once it stands where `m` puts it.
    fn across(&self, m: &Transform) -> f64 {
        let d: V = std::array::from_fn(|k| f64::from(self.high[k] - self.low[k]));
        let side = |i: usize| (0..3).map(|k| (m[i][k] * d[k]).abs()).sum::<f64>();
        (0..3).map(|i| side(i).powi(2)).sum::<f64>().sqrt()
    }
}

// ── What one sees ──────────────────────────────────────────────────────────

/// The sides a place is looked at from: a die's faces, edges and corners.
fn sides() -> Vec<V> {
    let mut out = vec![];
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    let v = [f64::from(x), f64::from(y), f64::from(z)];
                    let l = dot(v, v).sqrt();
                    out.push(v.map(|k| k / l));
                }
            }
        }
    }
    out
}

/// Which of the parts are the front most one anywhere, from any side.
fn seen(parts: &[(usize, Transform)], solids: &[Option<Solid>]) -> Vec<bool> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for (g, m) in parts {
        let s = solids[*g].as_ref().unwrap();
        for c in 0..8 {
            let p = put(
                m,
                std::array::from_fn(|k| {
                    f64::from(if c >> k & 1 == 1 { s.high[k] } else { s.low[k] })
                }),
            );
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let mid: V = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
    let views: Vec<Vec<bool>> = sides()
        .into_par_iter()
        .map(|f| {
            let r = if f[2].abs() > 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                let l = f[0].hypot(f[1]);
                [-f[1] / l, f[0] / l, 0.0]
            };
            let u = [
                r[1] * f[2] - r[2] * f[1],
                r[2] * f[0] - r[0] * f[2],
                r[0] * f[1] - r[1] * f[0],
            ];
            let half = |a: V| {
                (0..3)
                    .map(|k| (a[k] * (hi[k] - lo[k]) / 2.0).abs())
                    .sum::<f64>()
            };
            let scale = (SIDE as f64 / 2.0 - 1.0) / half(r).max(half(u));
            let mut near = vec![(f32::MAX, u32::MAX); SIDE * SIDE];
            let mut flat: Vec<[f32; 3]> = vec![];
            for (n, (g, m)) in parts.iter().enumerate() {
                let s = solids[*g].as_ref().unwrap();
                // straight from the file's frame to the picture's
                let row = |a: V, by: f64, to: f64| -> [f32; 4] {
                    let t = dot(a, [m[0][3], m[1][3], m[2][3]]) - dot(a, mid);
                    let e: V = std::array::from_fn(|j| dot(a, [m[0][j], m[1][j], m[2][j]]) * by);
                    [e[0] as f32, e[1] as f32, e[2] as f32, (t * by + to) as f32]
                };
                let mid = SIDE as f64 / 2.0;
                let rows = [row(r, scale, mid), row(u, scale, mid), row(f, 1.0, 0.0)];
                flat.clear();
                flat.extend(
                    s.corners
                        .iter()
                        .map(|p| rows.map(|w| w[0] * p[0] + w[1] * p[1] + w[2] * p[2] + w[3])),
                );
                for t in s.indices.as_chunks::<3>().0 {
                    let p = t.map(|i| flat[i as usize]);
                    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                        - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
                    if area.abs() < 1e-6 {
                        continue;
                    }
                    let span = |k: usize| {
                        let a = p[0][k].min(p[1][k]).min(p[2][k]);
                        let b = p[0][k].max(p[1][k]).max(p[2][k]);
                        (
                            (a - 0.5).ceil().max(0.0) as usize,
                            ((b - 0.5).floor() + 1.0).clamp(0.0, SIDE as f32) as usize,
                        )
                    };
                    let ((x0, x1), (y0, y1)) = (span(0), span(1));
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
                            let w = |i: usize, j: usize| {
                                ((p[j][0] - p[i][0]) * (qy - p[i][1])
                                    - (p[j][1] - p[i][1]) * (qx - p[i][0]))
                                    / area
                            };
                            let (c, a) = (w(0, 1), w(1, 2));
                            let b = 1.0 - a - c;
                            if a < 0.0 || b < 0.0 || c < 0.0 {
                                continue;
                            }
                            let z = a * p[0][2] + b * p[1][2] + c * p[2][2];
                            let px = &mut near[y * SIDE + x];
                            if z < px.0 {
                                *px = (z, n as u32);
                            }
                        }
                    }
                }
            }
            let mut out = vec![false; parts.len()];
            for (_, n) in near {
                if n != u32::MAX {
                    out[n as usize] = true;
                }
            }
            out
        })
        .collect();
    (0..parts.len())
        .map(|i| views.iter().any(|v| v[i]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of this size around the middle.
    fn cube(half: f32) -> Solid {
        let corners: Vec<[f32; 3]> = (0..8)
            .map(|c| std::array::from_fn(|k| if c >> k & 1 == 1 { half } else { -half }))
            .collect();
        let quads = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        let indices = quads
            .iter()
            .flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]])
            .collect();
        Solid {
            corners,
            indices,
            low: [-half; 3],
            high: [half; 3],
        }
    }
    fn at(x: f64) -> Transform {
        [
            [1.0, 0.0, 0.0, x],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]
    }

    #[test]
    fn a_part_inside_another_is_not_seen() {
        let solids = [Some(cube(50.0)), Some(cube(5.0))];
        let parts = [(0, at(0.0)), (1, at(10.0)), (1, at(80.0))];
        assert_eq!(seen(&parts, &solids), [true, false, true]);
    }

    #[test]
    fn it_is_packed_shape_by_shape() {
        let solids = [Some(cube(2.0)), None, Some(cube(4.0))];
        let parts = [(2, at(1.0)), (0, at(2.0)), (2, at(3.0))];
        let mut out = Outside::default();
        pack(&mut out, &parts.iter().collect::<Vec<_>>(), &solids);
        let of: Vec<_> = out
            .shapes
            .iter()
            .map(|s| (s.indices, s.parts, s.corners))
            .collect();
        assert_eq!(of, [([0, 36], [0, 1], [0, 8]), ([36, 36], [1, 2], [8, 8])]);
        assert_eq!(out.data.len(), 72 * 4 + 3 * 48 + 16 * 6);
        let x = |part: usize| {
            f32::from_le_bytes(out.data[72 * 4 + part * 48 + 12..][..4].try_into().unwrap())
        };
        assert_eq!([x(0), x(1), x(2)], [2.0, 1.0, 3.0]);
        assert_eq!(out.data[out.data.len() - 6..], [255; 6]);
    }

    #[test]
    fn a_hangar_and_a_pad_say_how_large_they_are() {
        let spot = |class: &str, name: &str| {
            let e = InteriorEntity {
                container: 0,
                id: None,
                class: None,
                class_name: class.into(),
                name: name.into(),
                transform: at(7.0),
                geometry: None,
                palette: None,
                links: vec![],
                area: None,
            };
            landing(&e).map(|s| (s.kind, s.size))
        };
        assert_eq!(
            spot("InstancedHangarGateway_Pyro_XLTop_RestStop", ""),
            Some((SpotKind::Hangar, Some(SpotSize::Xl)))
        );
        assert_eq!(
            spot("InstancedHangarGateway_Stanton_SmallFront_RestStop", ""),
            Some((SpotKind::Hangar, Some(SpotSize::Small)))
        );
        assert_eq!(
            spot("LandingArea", "[PROC]LandingArea_Pad_MedB-001"),
            Some((SpotKind::Pad, Some(SpotSize::Medium)))
        );
        assert_eq!(
            spot("LandingArea", "LandingArea"),
            Some((SpotKind::Pad, None))
        );
        assert_eq!(
            spot("DoorDefaultTemplate", "HangarDoor_LargeFront-001"),
            None
        );
    }
}
