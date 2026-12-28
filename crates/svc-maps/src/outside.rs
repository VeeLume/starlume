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
use sc_holotable::asset::{
    AssetSource, Guid, Material, MeshGeometry, RecordCollection, object_container::Socpak,
};
use sc_holotable::locations::{
    Bodies, Body, InteriorEntity, InteriorRoot, LocationInterior, ObjectContainers, Transform,
};
use serde::{Deserialize, Serialize};

use crate::ground::{Ground, Hole, Terrain};
use crate::sites::{self, Source};

type V = [f64; 3];

/// Raise it when an outside would come out different, like
/// [`MAP_REV`](crate::MAP_REV).
pub const OUTSIDE_REV: u32 = 6;
/// The same for the [`Placed`].
pub const PLACED_REV: u32 = 1;

/// A smaller part than this, corner to corner (m), is lost at a station's
/// size.
const LEAST: f64 = 3.0;
/// The same for what stands on the ground: an outpost is a tenth of that.
const LEAST_ON_GROUND: f64 = 1.5;
/// How far the ground hides what is under it, in reaches of the place, and at
/// least (m).
const AROUND: (f64, f64) = (2.0, 150.0);
/// What lies farther out (m) are the surroundings, not the place.
const REACH: f64 = 13_000.0;
/// The game's own detail level the shapes are read at: about an eighth of
/// the triangles, and hangars still look like hangars.
const LEVEL: u8 = 2;
/// How many pixels a side the pictures have that a part must show up in.
const SIDE: usize = 1600;
/// The page cuts no more holes into the ground than this.
const HOLES: usize = 48;
/// A part reaches so far (m) into the ground before it needs a hole there.
const SUNK: f64 = 0.1;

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
    /// Where on a planet or moon, if it stands on the ground of one.
    pub stands: Option<Stands>,
    /// Where the ground is open and one sees a part in it: from the place's
    /// frame into a box whose sides are at -1 and 1 (3 x 4 row-major).
    pub holes: Vec<[[f32; 4]; 3]>,
    /// Little endian, one after the other: every shape's triangles (`u32`,
    /// counted from the shape's first corner), where its parts stand (3 x 4
    /// row-major, `f32`), and its corners (3 `u16`, in 1/65535 of its box).
    pub data: Vec<u8>,
}

/// Where a place's own frame lies on its body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stands {
    /// Its origin, m from the body's middle, in the body's frame.
    pub at: [f64; 3],
    /// Its axes as the columns, row by row.
    pub turn: [[f64; 3]; 3],
}

/// Where the game files have a place: finding that takes seconds, for one as
/// long as for all of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    /// The file it is placed in, a body's own for what stands on one.
    socpak: String,
    at: Option<[f64; 3]>,
    turn: Option<[f64; 4]>,
    /// The files it is made of.
    roots: Vec<InteriorRoot>,
}

impl Placed {
    /// The planet or moon it is on or close to.
    pub fn body<'a>(&self, bodies: &'a Bodies) -> Option<&'a Body> {
        bodies.values().find(|b| b.container == self.socpak)
    }
}

/// Where the places of these star map entries are; one that stands nowhere in
/// this build is left out. Blocking for some seconds.
pub fn find_places(
    assets: &AssetSource,
    entries: &[String],
) -> anyhow::Result<HashMap<String, Placed>> {
    let graph = ObjectContainers::systems(assets, 1).context("reading the star systems")?;
    let find = |entry: &String| {
        let guid = entry.parse::<Guid>().ok()?;
        let (id, roots) = (graph.placements_of(guid).iter())
            .map(|id| (*id, graph.interior_roots(*id)))
            .max_by_key(|(_, roots)| roots.len())
            .filter(|(_, roots)| !roots.is_empty())?;
        let place = graph.get(id);
        let placed = Placed {
            socpak: place.socpak().to_owned(),
            at: place.position(),
            turn: place.rotation(),
            roots,
        };
        Some((entry.clone(), placed))
    };
    Ok(entries.iter().filter_map(find).collect())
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

/// The outside of a place. `maps` are the floor plans it has, `terrain` the
/// ground of the body it is on. Blocking for some seconds, on half the
/// processor's cores: the game may be running.
pub fn build_outside(
    assets: &AssetSource,
    place: &Placed,
    maps: &[String],
    terrain: Option<&Arc<Terrain>>,
) -> anyhow::Result<Outside> {
    crate::on_half_the_cores(|| {
        let ground = terrain.zip(place.at).and_then(|(terrain, at)| {
            Ground::under_place(terrain, at, place.turn.unwrap_or([1.0, 0.0, 0.0, 0.0]))
        });
        assemble(assets, &place.roots, maps, ground.as_ref())
    })?
}

fn assemble(
    assets: &AssetSource,
    roots: &[InteriorRoot],
    maps: &[String],
    ground: Option<&Ground>,
) -> anyhow::Result<Outside> {
    let site = LocationInterior::read(assets, roots, REACH).context("reading the place")?;
    let least = ground.map_or(LEAST, |_| LEAST_ON_GROUND);
    let (mut solids, mut parts) = parts_of(&site, assets, least);
    let mut floor = None;
    if let Some(ground) = ground {
        parts.retain(|(g, m)| !buried(ground, solids[*g].as_ref().unwrap(), m));
        if !parts.is_empty() {
            let (middle, reach) = most_of(&parts.iter().collect::<Vec<_>>(), &solids);
            let reach = (f64::from(reach) * AROUND.0).max(AROUND.1);
            floor = Solid::of(ground.piece([middle[0], middle[1]].map(f64::from), reach));
        }
    }
    let all = parts.len();
    // The ground hides things too, and nobody looks up through it.
    if let Some(floor) = floor {
        parts.push((solids.len(), STILL));
        solids.push(Some(floor));
    }
    let keep = seen(&parts, &solids, ground.is_some());
    let kept: Vec<&(usize, Transform)> = (parts[..all].iter().zip(keep))
        .filter_map(|(p, k)| k.then_some(p))
        .collect();
    if kept.is_empty() {
        return Err(anyhow!("the game files have nothing to see here"));
    }
    let (middle, radius) = most_of(&kept, &solids);
    let mut out = Outside {
        spots: spots_of(&site, maps, middle, ground),
        middle,
        radius,
        stands: ground.map(Ground::stands),
        holes: ground.map_or(vec![], |g| holes_of(g, &kept, &solids)),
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

/// Whether a part lies in the ground with all of it, and not in a hole.
fn buried(ground: &Ground, s: &Solid, m: &Transform) -> bool {
    let middle = std::array::from_fn(|k| f64::from(s.low[k] + s.high[k]) / 2.0);
    (s.box_corners().chain([middle]))
        .map(|p| put(m, p))
        .all(|p| ground.over(p) < 0.0 && !ground.open(p))
}

/// The holes that something is in, the largest first.
fn holes_of(
    ground: &Ground,
    parts: &[&(usize, Transform)],
    solids: &[Option<Solid>],
) -> Vec<[[f32; 4]; 3]> {
    let sunk: Vec<Vec<V>> = (parts.par_iter())
        .map(|(g, m)| {
            let corners = solids[*g].as_ref().unwrap().box_corners();
            corners.map(|p| put(m, p)).collect::<Vec<V>>()
        })
        .filter(|c| c.iter().any(|p| ground.over(*p) < -SUNK))
        .collect();
    let used = |h: &&Hole| {
        sunk.iter().any(|corners| {
            let mut ends = [[f64::MAX, f64::MIN]; 3];
            for p in corners {
                for (e, c) in ends.iter_mut().zip(put(h, *p)) {
                    *e = [e[0].min(c), e[1].max(c)];
                }
            }
            ends.iter().all(|e| e[0] < 1.0 && e[1] > -1.0)
        })
    };
    // The rows are the shorter, the larger the box.
    let small = |h: &Hole| {
        h.iter()
            .map(|r| dot([r[0], r[1], r[2]], [r[0], r[1], r[2]]))
            .product::<f64>()
    };
    let mut holes: Vec<&Hole> = ground.holes.iter().filter(used).collect();
    holes.sort_by(|a, b| small(a).total_cmp(&small(b)));
    (holes.into_iter().take(HOLES))
        .map(|h| h.map(|r| r.map(|x| x as f32)))
        .collect()
}

/// Every large enough part, as its solid (an index) and where it stands.
fn parts_of(
    site: &LocationInterior,
    assets: &AssetSource,
    least: f64,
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
                    let solid = mesh.and_then(|g| Solid::new(g, path, assets, &materials));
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
            near && solids[*g].as_ref().is_some_and(|s| s.across(m) >= least)
        })
        .collect();
    (solids, parts)
}

/// `middle` is where the floor plan of all of a place is marked.
fn spots_of(
    site: &LocationInterior,
    maps: &[String],
    middle: [f32; 3],
    ground: Option<&Ground>,
) -> Vec<OutsideSpot> {
    let guards = below(site, |s| s.contains(GUARDS));
    let mut out: Vec<OutsideSpot> = (site.entities.iter())
        .filter(|e| !guards[e.container])
        .filter_map(landing)
        .collect();
    for map in maps {
        let at: Vec<V> = match sites::site(map).map(|s| s.from) {
            Some(Source::Interior(path)) => {
                let inside = below(site, |s| s.trim_end_matches(".socpak").ends_with(path));
                (site.brushes.iter())
                    .filter(|b| inside[b.container])
                    .map(|b| [b.transform[0][3], b.transform[1][3], b.transform[2][3]])
                    .collect()
            }
            Some(Source::Outpost(_)) => vec![middle.map(f64::from)],
            None => continue,
        };
        if at.is_empty() {
            continue;
        }
        let n = at.len() as f64;
        let mut mid: V = std::array::from_fn(|k| at.iter().map(|p| p[k]).sum::<f64>() / n);
        // What lies underground is marked on the ground above it.
        if let Some(ground) = ground.filter(|g| g.over(mid) < 0.0) {
            mid = ground.under(mid);
        }
        out.push(OutsideSpot {
            kind: SpotKind::Inside,
            size: None,
            map: Some(map.clone()),
            at: mid.map(|x| x as f32),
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

/// Where a shape stands that is in the place's own frame already.
const STILL: Transform = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

fn put(m: &Transform, p: V) -> V {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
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

fn solid(assets: &AssetSource, path: &str, materials: &Materials) -> Option<Solid> {
    let g = MeshGeometry::read_shape_level(assets, path, LEVEL).ok()?;
    Solid::new(g, path, assets, materials)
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
        path: &str,
        assets: &AssetSource,
        materials: &Materials,
    ) -> Option<Self> {
        if path.to_ascii_lowercase().contains(PAINTED) {
            return None;
        }
        let known =
            (g.material_path(path)).map(|m| materials.solid(assets, &m.to_ascii_lowercase()));
        let (mut corners, mut indices) = (vec![], vec![]);
        let mut new: HashMap<(u32, Option<usize>), u32> = HashMap::new();
        for (s, at) in g.submeshes.iter().zip(g.submesh_transforms()) {
            let at: Transform = at.map(|r| r.map(f64::from));
            let solid = known.as_ref().and_then(|m| m.get(s.material as usize));
            if solid == Some(&false) {
                continue;
            }
            let range = s.first_index as usize..(s.first_index + s.index_count) as usize;
            for t in g.indices.get(range).unwrap_or(&[]).as_chunks::<3>().0 {
                if t.iter().any(|&v| v as usize >= g.positions.len()) {
                    continue;
                }
                for &v in t {
                    let k = *new.entry((v, s.node)).or_insert_with(|| {
                        let p = g.positions[v as usize];
                        corners.push(put(&at, p.map(f64::from)).map(|x| x as f32));
                        corners.len() as u32 - 1
                    });
                    indices.push(k);
                }
            }
        }
        Self::of((corners, indices))
    }
    /// `None` for one without a triangle, or with corners that are nowhere.
    fn of((corners, indices): (Vec<[f32; 3]>, Vec<u32>)) -> Option<Self> {
        let mut out = Solid {
            corners,
            indices,
            low: [f32::MAX; 3],
            high: [f32::MIN; 3],
        };
        for p in &out.corners {
            for k in 0..3 {
                out.low[k] = out.low[k].min(p[k]);
                out.high[k] = out.high[k].max(p[k]);
            }
        }
        let whole = out.corners.iter().flatten().all(|x| x.is_finite());
        (whole && !out.indices.is_empty()).then_some(out)
    }
    /// The corners of its box, in the file's own frame.
    fn box_corners(&self) -> impl Iterator<Item = V> + '_ {
        (0..8).map(|c| {
            std::array::from_fn(|k| {
                f64::from(if c >> k & 1 == 1 {
                    self.high[k]
                } else {
                    self.low[k]
                })
            })
        })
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

/// Which of the parts are the front most one anywhere, from any side; of what
/// stands on the ground from no side below it.
fn seen(parts: &[(usize, Transform)], solids: &[Option<Solid>], grounded: bool) -> Vec<bool> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for (g, m) in parts {
        let s = solids[*g].as_ref().unwrap();
        for p in s.box_corners() {
            let p = put(m, p);
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let mid: V = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
    let views: Vec<Vec<bool>> = sides()
        .into_par_iter()
        .filter(|f| !grounded || f[2] <= 0.0)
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
        assert_eq!(seen(&parts, &solids, false), [true, false, true]);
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

    /// Of ground at zero, a box in it is buried and one that sticks out is
    /// not; and what is under a sheet of ground is not seen from below.
    #[test]
    fn what_lies_in_the_ground_is_left_out() {
        let ground = Ground::flat(500_000.0, 0.0);
        let up = |z: f64| {
            let mut m = STILL;
            m[2][3] = z;
            m
        };
        let s = cube(5.0);
        let of = |z| buried(&ground, &s, &up(z));
        assert_eq!([of(-20.0), of(-3.0), of(5.0)], [true, false, false]);

        let floor = Solid::of(ground.piece([0.0, 0.0], 100.0));
        let solids = [Some(cube(5.0)), floor];
        let parts = [(0, up(-6.0)), (0, up(5.0)), (1, STILL)];
        assert!(seen(&parts, &solids, false)[0]);
        let above = seen(&parts, &solids, true);
        assert!(above[1] && above[2]);
    }

    #[test]
    fn what_lies_in_a_hole_is_seen_through_it() {
        let mut ground = Ground::flat(500_000.0, 0.0);
        let box_at = |x: f64| {
            [
                [0.1, 0.0, 0.0, -0.1 * x],
                [0.0, 0.1, 0.0, 0.0],
                [0.0, 0.0, 0.05, 0.0],
            ]
        };
        ground.holes = vec![box_at(40.0), box_at(0.0)];
        let mut deep = STILL;
        deep[2][3] = -8.0;
        assert!(!buried(&ground, &cube(5.0), &deep));
        let floor = Solid::of(ground.piece([0.0, 0.0], 100.0));
        let solids = [Some(cube(5.0)), floor];
        let parts = [(0, deep), (1, STILL)];
        assert!(seen(&parts, &solids, true)[0]);
        // Nothing is in the other one, a cave perhaps: that stays shut.
        let holes = holes_of(&ground, &[&parts[0]], &solids);
        assert_eq!(holes, [box_at(0.0).map(|r| r.map(|x| x as f32))]);
    }
}
