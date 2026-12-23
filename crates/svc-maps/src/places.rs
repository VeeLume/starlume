//! What stands in a site: doors with what they need, named rooms, and the places worth finding.
use crate::{
    geom::*,
    model::{DoorNeed, PlaceKind},
    site::{Site, V3, flat, put},
    tables::*,
};
use rayon::prelude::*;
use regex::{Regex, RegexBuilder};
use rustc_hash::{FxHashMap, FxHashSet};
use sc_holotable::asset::AssetSource;
use sc_holotable::locations::{AreaShape, InteriorEntity};

#[derive(Clone, Debug)]
pub struct Door {
    pub at: V2,
    pub z: f64,
    /// along the opening
    pub u: V2,
    pub width: f64,
    /// its model says how wide it is
    pub known: bool,
    pub need: Option<DoorNeed>,
    pub name: String,
    pub container: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: V3,
    pub kind: PlaceKind,
    pub name: &'static str,
    entity: usize,
}
pub struct Room {
    pub name: &'static str,
    pub container: usize,
    pub shape: Area,
    pub z: (f64, f64),
}
pub struct Places {
    pub doors: Vec<Door>,
    pub closets: Vec<Door>,
    pub rooms: Vec<Room>,
    pub used: Vec<Place>,
    pub starts: Vec<V3>,
}

fn any(p: &str) -> Regex {
    RegexBuilder::new(p).case_insensitive(true).build().unwrap()
}
struct Table<T: 'static>(Vec<(Regex, T)>);
impl<T: Copy> Table<T> {
    fn first(&self, text: &str) -> Option<T> {
        self.0.iter().find(|r| r.0.is_match(text)).map(|r| r.1)
    }
}
pub fn at(e: &InteriorEntity) -> V3 {
    std::array::from_fn(|i| e.transform[i][3])
}

impl Places {
    pub fn new(s: &Site, assets: &AssetSource) -> Self {
        let site = &s.raw;
        // the file name of a container, and the container around it that has one
        let stem = |c: usize| {
            site.containers[c].socpak.as_deref().map_or("", |p| {
                p.rsplit('/').next().unwrap().trim_end_matches(".socpak")
            })
        };
        let up = |c: usize| {
            let mut c = site.containers[c].parent;
            while let Some(i) = c
                && site.containers[i].socpak.is_none()
            {
                c = site.containers[i].parent
            }
            c
        };
        let palette = |e: &InteriorEntity| {
            e.palette
                .as_deref()
                .map_or("", |p| p.rsplit(['/', '\\']).next().unwrap())
                .to_string()
        };
        let (door, nodoor, closet) = (
            Regex::new(DOOR).unwrap(),
            Regex::new(NODOOR).unwrap(),
            Regex::new(CLOSET).unwrap(),
        );
        let shut = any(&format!("{CLOSET}|spawn_?closet|emptycloset"));
        let need = Table(NEED.iter().map(|r| (any(r.0), r.1)).collect());
        let room = Table(ROOM.iter().map(|r| (any(r.0), r.1)).collect());
        let place = Table(PLACE.iter().map(|r| (any(r.0), (r.1, r.2))).collect());
        let lift = Table(LIFT.iter().map(|r| (any(r.0), (r.1, r.2))).collect());

        let is_door: Vec<&InteriorEntity> = site
            .entities
            .iter()
            .filter(|e| door.is_match(&e.class_name) && !nodoor.is_match(&e.class_name))
            .collect();
        let mut models: Vec<&str> = is_door
            .iter()
            .filter_map(|e| e.geometry.as_deref())
            .collect();
        models.sort_unstable();
        models.dedup();
        let models: FxHashMap<&str, [[f32; 3]; 2]> = models
            .par_iter()
            .filter_map(|p| {
                Some((
                    *p,
                    sc_holotable::asset::MeshGeometry::read_shape(assets, p)
                        .ok()?
                        .bounds()?,
                ))
            })
            .collect();
        let (mut doors, mut closets) = (vec![], vec![]);
        for e in is_door {
            let size = e.geometry.as_deref().and_then(|g| models.get(g));
            let [lo, hi] = size.map_or([[-1.0, -0.15, 0.0], [1.0, 0.15, 2.5]], |b| {
                b.map(|p| p.map(f64::from))
            });
            let m = &e.transform;
            let long = |k: usize| (m[0][k].powi(2) + m[1][k].powi(2) + m[2][k].powi(2)).sqrt();
            if m[2][2].abs() < 0.7 * long(2) {
                continue;
            } // hatches in floors and ceilings
            let k = usize::from(hi[0] - lo[0] < hi[1] - lo[1]);
            let l = m[0][k].hypot(m[1][k]);
            let mid = put(m, std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0));
            let d = Door {
                at: flat(mid),
                z: m[2][3] + lo[2],
                u: [m[0][k] / l, m[1][k] / l],
                width: ((hi[k] - lo[k]) * long(k)).clamp(1.2, 12.0),
                known: size.is_some(),
                need: need.first(&format!("{}|{}|{}", e.class_name, palette(e), e.name)),
                name: e.name.clone(),
                container: e.container,
            };
            if e.class_name.contains("Airlock_L") {
                // one object, two doors: measured on the sills of its module
                doors.extend([-4.7, 4.7].map(|o| Door {
                    at: along(d.at, [-d.u[1], d.u[0]], o),
                    ..d.clone()
                }));
            } else if closet.is_match(&e.class_name) || shut.is_match(stem(e.container)) {
                closets.push(d)
            } else {
                doors.push(d)
            }
        }

        let hidden = any("spawncloset|shaft|KillZone|Vent");
        let mut rooms = vec![];
        for a in &site.entities {
            let Some(area) = &a.area else { continue };
            for &r in &area.entities {
                let r = &site.entities[r];
                if r.class_name != "Room" || hidden.is_match(&r.name) {
                    continue;
                }
                let name = room
                    .first(&r.name)
                    .or_else(|| room.first(stem(a.container)))
                    .or_else(|| up(a.container).and_then(|c| room.first(stem(c))));
                if let (Some(name), Some((shape, z))) = (name, outline(a, &area.shape)) {
                    rooms.push(Room {
                        name,
                        container: a.container,
                        shape,
                        z,
                    })
                }
            }
        }

        let quiet = Regex::new("Audio|Light|^Track|Sound").unwrap();
        let used = site
            .entities
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if quiet.is_match(&e.class_name) {
                    return None;
                }
                let (kind, name) = if e.class_name.starts_with("TransitGateway") {
                    std::iter::successors(Some(e.container), |c| up(*c))
                        .find_map(|c| lift.first(stem(c)))
                        .unwrap_or((PlaceKind::Lift, "Lift"))
                } else {
                    place
                        .first(&format!("{}|{}|{}", e.class_name, e.name, palette(e)))
                        .or_else(|| place.first(&e.class_name))?
                };
                Some(Place {
                    at: at(e),
                    kind,
                    name,
                    entity: i,
                })
            })
            .collect();
        let start = Regex::new("SafeTeleportPoint|TransitGateway|SpawnPoint|GoToPoint|RoomConnector|^Door|Door_|DoorDefault|^Ladder$").unwrap();
        let starts = site
            .entities
            .iter()
            .filter(|e| start.is_match(&e.class_name))
            .map(at)
            .collect();
        Places {
            doors,
            closets,
            rooms,
            used,
            starts,
        }
    }
    /// The places without repeats: a rack with six slots is one thing to find.
    pub fn distinct(&self) -> Vec<Place> {
        let mut seen = FxHashSet::default();
        self.used
            .iter()
            .filter(|p| {
                seen.insert((
                    p.kind,
                    (p.at[0] / 2.5).round() as i32,
                    (p.at[1] / 2.5).round() as i32,
                    (p.at[2] / 2.0).round() as i32,
                ))
            })
            .copied()
            .collect()
    }
}

/// An area seen from above, and from where to where it goes up.
fn outline(e: &InteriorEntity, s: &AreaShape) -> Option<(Area, (f64, f64))> {
    let (p, h): (Vec<V3>, f64) = match s {
        AreaShape::Box { min: a, max: b } => (
            vec![
                [a[0], a[1], a[2]],
                [b[0], a[1], a[2]],
                [b[0], b[1], a[2]],
                [a[0], b[1], a[2]],
            ],
            b[2] - a[2],
        ),
        AreaShape::Outline { points, height } => {
            (points.clone(), if *height == 0.0 { 5.0 } else { *height })
        }
        _ => return None,
    };
    if p.len() < 3 {
        return None;
    }
    let p: Vec<V3> = p.into_iter().map(|p| put(&e.transform, p)).collect();
    let z = p.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
    let a = Area::odd(vec![p.iter().map(|p| pt(flat(*p))).collect()]);
    (!a.none() && a.size < 9000.0).then_some((a, (z, z + h)))
}
