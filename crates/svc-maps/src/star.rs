//! The star map: every body and every place one can travel to, sorted into
//! what a player calls it.
//!
//! The game files say little about a place: an outpost is an `Outpost`, a
//! rest stop is `ManmadeVisibleOnInteraction`, a Lagrange point and the
//! station at it are two entries at one spot. [`StarIndex::sort`] turns that
//! into one list per system: what kind of place it is, which body it is at,
//! what of it is the same spot, and which floor plans are of it.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::SITES;

/// Every system with something in it, those with the most places first.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StarMap {
    pub systems: Vec<StarSystem>,
    /// Ways into another system, once per direction: the ids of the two
    /// places they join.
    pub links: Vec<[String; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StarSystem {
    pub name: String,
    pub bodies: Vec<StarBody>,
    pub places: Vec<StarPlace>,
}

/// A planet or moon.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StarBody {
    /// Its star map entry.
    pub id: String,
    pub name: String,
    /// `stanton1`, and `stanton1a` for its first moon.
    pub code: String,
    /// The planet a moon circles.
    pub moon_of: Option<String>,
    /// From the star, Gm.
    pub position: [f64; 3],
    /// km.
    pub radius: f64,
    pub air: bool,
    /// How long its day is, hours; `None`: it does not turn.
    pub day: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StarPlace {
    /// Its star map entry.
    pub id: String,
    pub name: String,
    pub kind: StarKind,
    /// What an outpost is.
    pub outpost: Option<OutpostKind>,
    /// From the star, Gm.
    pub position: [f64; 3],
    /// The body it is on, or close to.
    pub at: Option<String>,
    /// From that body's middle, km.
    pub offset: Option<[f64; 3]>,
    /// The Lagrange point or jump point it stands at, as the game names it.
    pub point: Option<String>,
    /// The planet a Lagrange point, or the rest stop at it, belongs to.
    pub around: Option<String>,
    pub refinery: bool,
    /// Its floor plans ([`crate::MapSite::id`]).
    pub maps: Vec<String>,
    /// One can look around it ([`crate::build_outside`]).
    pub outside: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum StarKind {
    City,
    Station,
    /// A jump point, with the station at it where there is one.
    Gateway,
    /// A Lagrange point without a station.
    Lagrange,
    /// A base in or on an asteroid.
    Rock,
    Outpost,
    /// A comm array.
    Array,
}

/// What an outpost is for, read from its name: the game files do not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum OutpostKind {
    Laser,
    Onyx,
    Aid,
    Security,
    Research,
    Mining,
    Industry,
    Derelict,
    Camp,
}

/// A planet or moon as the game files have it.
#[derive(Debug, Clone)]
pub struct RawBody {
    pub guid: String,
    pub name: String,
    pub code: String,
    pub system: String,
    /// From the star, m.
    pub position: [f64; 3],
    /// m.
    pub radius: f64,
    pub air: bool,
    /// Hours.
    pub day: f64,
}

/// Anything one can set as a destination.
#[derive(Debug, Clone)]
pub struct RawPlace {
    pub guid: String,
    pub name: String,
    pub kind: RawKind,
    pub system: String,
    /// From the star, m.
    pub position: [f64; 3],
    /// What it stands on or circles.
    pub anchor: Option<String>,
    /// From the anchor, m, in the anchor's own frame.
    pub local: Option<[f64; 3]>,
}

/// The star map's own types, as far as they tell something apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    LagrangePoint,
    JumpPoint,
    LandingZone,
    Manmade,
    Asteroid,
    Outpost,
    /// Shown elsewhere or not at all: bodies, points of interest.
    Other,
}

/// Bodies closer than this are what a place is at (Gm).
const AT_BODY: f64 = 0.02;
/// An asteroid base has to be closer to count as one of a body's.
const AT_BODY_ROCK: f64 = 0.002;
/// Farther out it still counts to the planet whose belt it is in.
const IN_BELT: f64 = 0.35;
/// A station this close to a Lagrange or jump point stands at it.
const AT_POINT: f64 = 0.06;

/// The sorted map, and which entries were folded into which place.
#[derive(Debug, Clone, Default)]
pub struct StarIndex {
    pub map: StarMap,
    ids: HashSet<String>,
    same: HashMap<String, String>,
    points: HashMap<String, [f64; 3]>,
}

impl StarIndex {
    pub fn sort(bodies: Vec<RawBody>, places: Vec<RawPlace>, links: &[[String; 2]]) -> Self {
        let mut names: Vec<String> = Vec::new();
        for system in bodies
            .iter()
            .map(|b| &b.system)
            .chain(places.iter().map(|p| &p.system))
        {
            if !names.contains(system) {
                names.push(system.clone());
            }
        }
        let mut same = HashMap::new();
        let mut points = HashMap::new();
        let mut systems: Vec<StarSystem> = names
            .into_iter()
            .map(|name| {
                let bodies = sort_bodies(bodies.iter().filter(|b| b.system == name));
                let of = places.iter().filter(|p| p.system == name);
                let places = sort_places(of, &bodies, &mut same, &mut points);
                StarSystem {
                    name,
                    bodies,
                    places,
                }
            })
            .collect();
        systems.sort_by(|a, b| {
            (b.places.len().cmp(&a.places.len())).then_with(|| a.name.cmp(&b.name))
        });
        let ids: HashSet<String> = systems
            .iter()
            .flat_map(|s| (s.bodies.iter().map(|b| &b.id)).chain(s.places.iter().map(|p| &p.id)))
            .cloned()
            .collect();
        let mut index = Self {
            map: StarMap::default(),
            ids,
            same,
            points,
        };
        index.map.links = links
            .iter()
            .filter_map(|[a, b]| Some([index.id(a)?.to_owned(), index.id(b)?.to_owned()]))
            .collect();
        index.map.links.sort();
        index.map.systems = systems;
        index
    }

    /// There is a refinery at this place ([`StarPlace::id`]).
    pub fn set_refinery(&mut self, id: &str) {
        let places = self.map.systems.iter_mut().flat_map(|s| &mut s.places);
        for place in places.filter(|p| p.id == id) {
            place.refinery = true;
        }
    }

    /// Where the Lagrange or jump point is that a station stands at, Gm: up
    /// to some 15,000 km from it. A long jump to the station ends there.
    pub fn point_of(&self, id: &str) -> Option<[f64; 3]> {
        self.points.get(id).copied()
    }

    /// The place on the map a star map entry is, if it is one.
    pub fn id(&self, guid: &str) -> Option<&str> {
        let guid = self.same.get(guid).map_or(guid, String::as_str);
        self.ids.get(guid).map(String::as_str)
    }

    /// The system a body or place of the map ([`Self::id`]) is in.
    pub fn system_of(&self, id: &str) -> Option<&str> {
        (self.map.systems.iter())
            .find(|s| s.bodies.iter().any(|b| b.id == id) || s.places.iter().any(|p| p.id == id))
            .map(|s| s.name.as_str())
    }

    /// What a body or place of the map ([`Self::id`]) is called.
    pub fn name_of(&self, id: &str) -> Option<&str> {
        self.map.systems.iter().find_map(|s| {
            let bodies = s.bodies.iter().map(|b| (&b.id, &b.name));
            (bodies.chain(s.places.iter().map(|p| (&p.id, &p.name))))
                .find(|(of, _)| *of == id)
                .map(|(_, name)| name.as_str())
        })
    }

    /// The place of a system that goes by one of `names` elsewhere, the best
    /// name first: spelling aside, then without what only one side adds
    /// ("Checkmate Station" is Checkmate, "Pyro Gateway (Stanton)" is Pyro
    /// Gateway). `None` unless one place has it.
    pub fn named(&self, system: &str, names: &[String]) -> Option<&str> {
        let places = &self.map.systems.iter().find(|s| s.name == system)?.places;
        let only = |key: fn(&str) -> String, name: &str| {
            let wanted = key(name);
            let mut of = places.iter().filter(|p| key(&p.name) == wanted);
            let place = of.next()?;
            of.next().is_none().then_some(place.id.as_str())
        };
        [letters, bare]
            .into_iter()
            .find_map(|key: fn(&str) -> String| names.iter().find_map(|name| only(key, name)))
    }

    /// The place a log line calls `location_ht_a_logistics_l_001 (Covalex
    /// Depot Y4YG32)`: what comes first is a layout many places share, only
    /// the name in brackets tells which. `None` unless one place has it.
    pub fn logged(&self, text: &str) -> Option<&str> {
        let (_, name) = text.strip_suffix(')')?.rsplit_once(" (")?;
        let mut of = (self.map.systems.iter().flat_map(|s| &s.places)).filter(|p| p.name == name);
        let place = of.next()?;
        of.next().is_none().then_some(place.id.as_str())
    }
}

/// Lowercase letters and digits only.
fn letters(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
/// [`letters`] without what is in brackets and what the place is.
fn bare(name: &str) -> String {
    let name = name.split(" (").next().unwrap_or(name);
    let name = [" Station", " Outpost"]
        .iter()
        .find_map(|what| name.strip_suffix(what))
        .unwrap_or(name);
    letters(name)
}

fn gm(m: [f64; 3]) -> [f64; 3] {
    m.map(|v| v / 1e9)
}
fn between(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}
/// To the metre: the rest is noise that only makes the page's data longer.
fn metres(km: [f64; 3]) -> [f64; 3] {
    km.map(|v| (v * 1e3).round() / 1e3)
}

fn sort_bodies<'a>(raw: impl Iterator<Item = &'a RawBody>) -> Vec<StarBody> {
    let mut raw: Vec<&RawBody> = raw.collect();
    raw.sort_by(|a, b| a.code.cmp(&b.code));
    let id_of = |code: &str| raw.iter().find(|b| b.code == code).map(|b| b.guid.clone());
    raw.iter()
        .map(|b| StarBody {
            id: b.guid.clone(),
            name: b.name.clone(),
            code: b.code.clone(),
            moon_of: b
                .code
                .strip_suffix(|c: char| c.is_ascii_lowercase())
                .filter(|planet| planet.ends_with(|c: char| c.is_ascii_digit()))
                .and_then(id_of),
            position: gm(b.position),
            radius: b.radius / 1e3,
            air: b.air,
            day: (b.day > 0.0).then_some(b.day),
        })
        .collect()
}

/// The kind of a place, `None` for what is no destination of its own.
fn kind_of(p: &RawPlace) -> Option<StarKind> {
    let n = p.name.as_str();
    match p.kind {
        // "ARC L4-A" is a spot beside the point, for the game's own use.
        RawKind::LagrangePoint => (!SIDE_POINT.is_match(n)).then_some(StarKind::Lagrange),
        RawKind::JumpPoint => (!n.contains("Wreck")).then_some(StarKind::Gateway),
        RawKind::LandingZone => Some(StarKind::City),
        RawKind::Manmade if n == "Levski" => Some(StarKind::City),
        RawKind::Manmade if n.starts_with("Comm Array") => Some(StarKind::Array),
        RawKind::Manmade if n.contains("Gateway") => Some(StarKind::Gateway),
        RawKind::Manmade => Some(StarKind::Station),
        RawKind::Asteroid if n == "Levski" => Some(StarKind::City),
        RawKind::Asteroid => Some(StarKind::Rock),
        RawKind::Outpost if n.starts_with("Comm Array") => Some(StarKind::Array),
        RawKind::Outpost => Some(StarKind::Outpost),
        RawKind::Other => None,
    }
}

static SIDE_POINT: LazyLock<Regex> = LazyLock::new(|| pattern(r"L\d-[A-Z]$"));
/// The first that fits counts.
static OUTPOSTS: LazyLock<Vec<(OutpostKind, Regex)>> = LazyLock::new(|| {
    use OutpostKind::*;
    [
        (Laser, r"\b(OLP|PAF)\b"),
        (Onyx, r"^Onyx "),
        (Aid, r"(Aid|Emergency) Shelter"),
        (Security, r"Security|^HDSF"),
        (Research, r"Research"),
        (Mining, r"^HDMS|Mining|Mines|Mineral| Ore$"),
        (
            Industry,
            r"Process|Production|Distribution|Depot|Logistics|Data ?Center|OpCenter|^HDPC|^HDRSO|Workcenter|Manufactur|Reclamation|Waste|Salvage|Scrap|Transport Hub",
        ),
        (Derelict, r"^Derelict"),
    ]
    .map(|(kind, p)| (kind, pattern(p)))
    .into()
});

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("a pattern of this file")
}

fn outpost_of(name: &str) -> OutpostKind {
    OUTPOSTS
        .iter()
        .find(|(_, p)| p.is_match(name))
        .map_or(OutpostKind::Camp, |(kind, _)| *kind)
}

/// The planet a Lagrange point's name counts from: "HUR L4" is Hurston's,
/// "PYR2 L4" that of Pyro's second planet.
fn planet_of(point: &str, bodies: &[StarBody]) -> Option<String> {
    let (tag, _) = point.split_once([' ', '-'])?;
    let number = tag.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    bodies
        .iter()
        .filter(|b| b.moon_of.is_none())
        .find(|b| {
            if number.is_empty() {
                b.name.to_uppercase().starts_with(tag)
            } else {
                b.code.trim_start_matches(|c: char| c.is_ascii_lowercase()) == number
            }
        })
        .map(|b| b.id.clone())
}

fn sort_places<'a>(
    raw: impl Iterator<Item = &'a RawPlace>,
    bodies: &[StarBody],
    same: &mut HashMap<String, String>,
    points_at: &mut HashMap<String, [f64; 3]>,
) -> Vec<StarPlace> {
    let mut out: Vec<StarPlace> = Vec::new();
    let mut points: Vec<StarPlace> = Vec::new();
    let mut raw: Vec<&RawPlace> = raw.collect();
    raw.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.guid.cmp(&b.guid)));
    for p in raw {
        let Some(kind) = kind_of(p) else { continue };
        let position = gm(p.position);
        let rock = kind == StarKind::Rock;
        let closest = |among: &mut dyn Iterator<Item = &'_ StarBody>, within: f64| {
            among
                .map(|b| (between(b.position, position), b))
                .filter(|(d, _)| *d < within)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, b)| b.clone())
        };
        let anchor = bodies
            .iter()
            .find(|b| !rock && p.anchor.as_deref() == Some(b.id.as_str()));
        let on = anchor.cloned().or_else(|| {
            let near = if rock { AT_BODY_ROCK } else { AT_BODY };
            closest(&mut bodies.iter(), near).or_else(|| {
                rock.then(|| closest(&mut bodies.iter().filter(|b| b.moon_of.is_none()), IN_BELT))?
            })
        });
        let offset = on.as_ref().map(|b| {
            let local = p.local.filter(|_| anchor.is_some());
            metres(local.map_or_else(
                || std::array::from_fn(|i| (position[i] - b.position[i]) * 1e6),
                |l| l.map(|v| v / 1e3),
            ))
        });
        let at = on.map(|b| b.id);
        // The files hold some places twice, at one spot.
        if let Some(twin) = out
            .iter_mut()
            .find(|o| o.name == p.name && o.at == at && between(o.position, position) < 1e-4)
        {
            same.insert(p.guid.clone(), twin.id.clone());
            continue;
        }
        let place = StarPlace {
            id: p.guid.clone(),
            name: p.name.clone(),
            kind,
            outpost: (kind == StarKind::Outpost).then(|| outpost_of(&p.name)),
            position,
            at,
            offset,
            point: None,
            around: (kind == StarKind::Lagrange)
                .then(|| planet_of(&p.name, bodies))
                .flatten(),
            refinery: false,
            maps: SITES
                .iter()
                .filter(|s| s.is_of(&p.guid, &p.name))
                .map(|s| s.id.to_owned())
                .collect(),
            outside: matches!(
                kind,
                StarKind::Station | StarKind::Gateway | StarKind::Outpost
            ) && p.kind != RawKind::JumpPoint
                && !crate::outside::NOWHERE
                    .iter()
                    .any(|n| p.name.starts_with(n)),
        };
        if p.kind == RawKind::JumpPoint || kind == StarKind::Lagrange {
            points.push(place);
        } else {
            out.push(place);
        }
    }
    // A station at a point is that point's place; the point itself goes.
    for point in points {
        let wanted = [StarKind::Station, StarKind::Gateway];
        let station = out
            .iter_mut()
            .filter(|o| wanted.contains(&o.kind) && o.point.is_none())
            .map(|o| (between(o.position, point.position), o))
            .filter(|(d, _)| *d < AT_POINT)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, o)| o);
        match station {
            Some(station) => {
                if point.kind == StarKind::Gateway {
                    station.kind = StarKind::Gateway;
                }
                station.point = Some(point.name);
                station.around = point.around;
                points_at.insert(station.id.clone(), point.position);
                same.insert(point.id, station.id.clone());
            }
            None => out.push(point),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(guid: &str, name: &str, code: &str, x: f64) -> RawBody {
        RawBody {
            guid: guid.into(),
            name: name.into(),
            code: code.into(),
            system: "Stanton".into(),
            position: [x * 1e9, 0.0, 0.0],
            radius: 1e6,
            air: true,
            day: 2.5,
        }
    }
    fn at(guid: &str, name: &str, kind: RawKind, x: f64) -> RawPlace {
        RawPlace {
            guid: guid.into(),
            name: name.into(),
            kind,
            system: "Stanton".into(),
            position: [x * 1e9, 0.0, 0.0],
            anchor: None,
            local: None,
        }
    }
    fn sorted(places: Vec<RawPlace>) -> StarIndex {
        let bodies = vec![
            body("arial", "Arial", "stanton1a", 10.04),
            body("hurston", "Hurston", "stanton1", 10.0),
        ];
        StarIndex::sort(bodies, places, &[])
    }
    fn only(index: &StarIndex) -> &StarPlace {
        let [place] = index.map.systems[0].places.as_slice() else {
            panic!("{:?}", index.map.systems[0].places)
        };
        place
    }

    #[test]
    fn a_moon_knows_its_planet() {
        let index = sorted(vec![]);
        let [planet, moon] = index.map.systems[0].bodies.as_slice() else {
            panic!()
        };
        assert_eq!(planet.moon_of, None);
        assert_eq!(moon.moon_of.as_deref(), Some("hurston"));
    }

    #[test]
    fn a_logged_place_is_found_by_the_name_in_brackets() {
        let index = sorted(vec![
            at("depot", "Covalex Depot Y4YG32", RawKind::Manmade, 3.0),
            at("a", "Sunny Pride", RawKind::Asteroid, 5.0),
            at("b", "Sunny Pride", RawKind::Asteroid, 6.0),
        ]);
        let logged = |text| index.logged(text);
        assert_eq!(
            logged("location_ht_a_logistics_l_001 (Covalex Depot Y4YG32)"),
            Some("depot")
        );
        assert_eq!(logged("cluster_ht_a_surveyance_s_005 (Sunny Pride)"), None);
        assert_eq!(logged("Nyx_Levski"), None);
    }

    #[test]
    fn a_place_is_found_by_the_name_others_give_it() {
        let index = sorted(vec![
            at("mate", "Checkmate", RawKind::Manmade, 1.0),
            at("gate", "Pyro Gateway", RawKind::JumpPoint, 2.0),
            at("hex", "Grim HEX", RawKind::Manmade, 3.0),
            at("one", "Mining Base", RawKind::Asteroid, 4.0),
            at("two", "Mining Base", RawKind::Asteroid, 5.0),
        ]);
        let system = index.map.systems[0].name.clone();
        let named = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
            index.named(&system, &names)
        };
        assert_eq!(named(&["Checkmate Station"]), Some("mate"));
        assert_eq!(named(&["Pyro Gateway (Stanton)"]), Some("gate"));
        assert_eq!(
            named(&["Green Imperial Housing Exchange", "Grim Hex"]),
            Some("hex")
        );
        assert_eq!(named(&["Mining Base"]), None, "two go by it");
        assert_eq!(index.named("Elsewhere", &["Checkmate".into()]), None);
    }

    #[test]
    fn a_rest_stop_and_its_lagrange_point_are_one_place() {
        let mut index = sorted(vec![
            at("l1", "HUR L1", RawKind::LagrangePoint, 9.0),
            at("side", "HUR L1-A", RawKind::LagrangePoint, 9.0),
            at(
                "stop",
                "HUR-L1 Green Glade Station",
                RawKind::Manmade,
                9.0001,
            ),
        ]);
        index.set_refinery("stop");
        let stop = only(&index);
        assert_eq!(stop.kind, StarKind::Station);
        assert_eq!(stop.point.as_deref(), Some("HUR L1"));
        assert_eq!(stop.around.as_deref(), Some("hurston"));
        assert!(stop.refinery);
        assert_eq!(index.id("l1"), Some("stop"));
        assert_eq!(index.point_of("stop"), Some([9.0, 0.0, 0.0]));
        assert_eq!(index.id("elsewhere"), None);
    }

    #[test]
    fn a_lagrange_point_alone_stays_and_finds_its_planet_by_number() {
        let index = sorted(vec![at("p", "STA1 L4", RawKind::LagrangePoint, 5.0)]);
        assert_eq!(only(&index).kind, StarKind::Lagrange);
        assert_eq!(only(&index).around.as_deref(), Some("hurston"));
    }

    #[test]
    fn links_join_the_gateways_at_their_jump_points() {
        let places = vec![
            at(
                "jump",
                "Stanton - Pyro Jump Point",
                RawKind::JumpPoint,
                30.0,
            ),
            at("gate", "Pyro Gateway", RawKind::Manmade, 30.001),
            at(
                "bare",
                "Stanton - Terra Jump Point",
                RawKind::JumpPoint,
                50.0,
            ),
        ];
        let links = [
            ["jump".to_owned(), "bare".to_owned()],
            ["jump".to_owned(), "gone".to_owned()],
        ];
        let index = StarIndex::sort(vec![], places, &links);
        assert_eq!(index.map.links, [["gate".to_owned(), "bare".to_owned()]]);
    }

    #[test]
    fn a_place_on_the_ground_counts_from_its_body() {
        let mut post = at("post", "Security Post Wan", RawKind::Outpost, 10.04);
        post.anchor = Some("arial".into());
        post.local = Some([0.0, 0.0, 344_000.0]);
        let index = sorted(vec![post]);
        assert_eq!(only(&index).at.as_deref(), Some("arial"));
        assert_eq!(only(&index).offset, Some([0.0, 0.0, 344.0]));
        assert_eq!(only(&index).outpost, Some(OutpostKind::Security));
    }

    #[test]
    fn a_belt_base_counts_to_its_planet_and_a_far_one_to_none() {
        let index = sorted(vec![
            at("belt", "Mining Base #1", RawKind::Asteroid, 10.2),
            at("far", "Mining Base #2", RawKind::Asteroid, 20.0),
        ]);
        let at: Vec<_> = (index.map.systems[0].places.iter())
            .map(|p| p.at.as_deref())
            .collect();
        assert_eq!(at, [Some("hurston"), None]);
    }

    #[test]
    fn outposts_are_told_apart_by_name() {
        for (name, kind) in [
            ("Lamina PAF-I", OutpostKind::Laser),
            ("Onyx Facility S1A1", OutpostKind::Onyx),
            ("Shubin Mining Facility SCD-1", OutpostKind::Mining),
            ("Farro Data Center I", OutpostKind::Industry),
            ("MT DataCenter QVX-J88-J", OutpostKind::Industry),
            ("The Golden Riviera", OutpostKind::Camp),
        ] {
            assert_eq!(outpost_of(name), kind, "{name}");
        }
    }

    #[test]
    fn places_know_their_floor_plans() {
        let index = sorted(vec![at("c", "Checkmate", RawKind::Manmade, 5.0)]);
        assert_eq!(only(&index).maps, ["checkmate", "checkmate-rewards"]);
    }
}
