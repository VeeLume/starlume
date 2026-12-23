//! The places that have a map, and where each one's parts come from.
//!
//! An interior is one object container; places that share a layout (every
//! Onyx Facility, every Lazarus Complex) share a map. A place on a planet or
//! moon is many containers around one star map entry, which sc-holotable
//! gathers by who owns them.

use anyhow::{Context, anyhow};
use sc_holotable::asset::{AssetSource, Guid};
use sc_holotable::locations::{InteriorRoot, ObjectContainers, Transform};

use crate::PlaceMap;

/// Where a map's parts come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// One object container, below `objectcontainers/pu/`.
    Interior(&'static str),
    /// Everything that belongs to a star map entry on a planet or moon.
    Outpost(&'static str),
}

/// A map one can ask for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapSite {
    /// Names its file; never changes.
    pub id: &'static str,
    /// The place, as the game calls it.
    pub name: &'static str,
    /// Which part, where a place has several maps.
    pub part: Option<&'static str>,
    /// What one goes there for, or what kind of place it is: maps with the
    /// same one stand together.
    pub group: &'static str,
    pub system: &'static str,
    /// Where in the system, or which ones share this layout.
    pub near: &'static str,
    pub from: Source,
    /// How the star map names the places that look so inside, up to where
    /// they differ. Empty: the entry in [`Source::Outpost`] alone, or none.
    pub inside: &'static str,
    /// Leave out what lies farther from the middle than this (m): a
    /// container can hold its surroundings.
    pub reach: f64,
}

const fn map(
    id: &'static str,
    name: &'static str,
    part: Option<&'static str>,
    [group, system, near]: [&'static str; 3],
    from: Source,
    inside: &'static str,
    reach: f64,
) -> MapSite {
    MapSite {
        id,
        name,
        part,
        group,
        system,
        near,
        from,
        inside,
        reach,
    }
}

use Source::{Interior, Outpost};

/// Every map, those of one place together.
#[rustfmt::skip]
pub const SITES: &[MapSite] = &[
    map("checkmate", "Checkmate", Some("Contested Zone"), ["Contested Zones", "Pyro", "PYR2 L4"], Interior("loc/mod/pyro/station/ser/reststop_opendungeon/p2l4_contestedzone"), "Checkmate", 5000.0),
    map("checkmate-rewards", "Checkmate", Some("Reward deck"), ["Contested Zones", "Pyro", "PYR2 L4"], Interior("loc/mod/pyro/station/ser/reststop_opendungeon/rs_cz_rewards_001"), "Checkmate", 5000.0),
    map("orbituary", "Orbituary", Some("Contested Zone"), ["Contested Zones", "Pyro", "Bloom, low orbit"], Interior("loc/mod/pyro/station/ser/reststop_opendungeon/p5l2_contestedzone"), "Orbituary", 5000.0),
    map("orbituary-rewards", "Orbituary", Some("Reward deck"), ["Contested Zones", "Pyro", "Bloom, low orbit"], Interior("loc/mod/pyro/station/ser/reststop_opendungeon/rs_cz_rewards_003"), "Orbituary", 5000.0),
    map("ruin-station", "Ruin Station", Some("Ghost Arena"), ["Contested Zones", "Pyro", "Terminus, low orbit"], Interior("loc/mod/pyro/station/ser/reststop_opendungeon/rs_opendungeon_rund_002"), "Ruin Station", 5000.0),
    map("executive-hangar", "Executive Hangar", None, ["Executive Hangar", "Pyro", "PYAM-EXHANG-0-1"], Interior("loc/mod/pyro/asteroid_base/ext/ab_assembled/ab_pyro_asmbl_01_dung_exec_001a"), "PYAM-EXHANG-", 5000.0),
    map("supervisor-base", "Supervisor base", None, ["Executive Hangar", "Pyro", "PYAM-SUPVISR-3-4 and 3-5"], Interior("loc/mod/pyro/asteroid_base/ext/ab_assembled/ab_pyro_asmbl_01_dung_001"), "PYAM-SUPVISR-", 5000.0),
    map("onyx-lobby", "Onyx Facility", Some("Lobby"), ["Onyx Facility", "Stanton", "On several moons"], Interior("loc/mod/ugf/asd/layout/int/layout_int_transit_001"), "Onyx Facility ", 5000.0),
    map("onyx-engineering", "Onyx Facility", Some("Engineering"), ["Onyx Facility", "Stanton", "On several moons"], Interior("loc/mod/ugf/asd/layout/int/layout_int_power_001"), "Onyx Facility ", 5000.0),
    map("onyx-research", "Onyx Facility", Some("Research"), ["Onyx Facility", "Stanton", "On several moons"], Interior("loc/mod/ugf/asd/layout/int/layout_int_lab_004"), "Onyx Facility ", 5000.0),
    map("onyx-science", "Onyx Facility", Some("Science"), ["Onyx Facility", "Stanton", "On several moons"], Interior("loc/mod/ugf/asd/layout/int/layout_int_science_001"), "Onyx Facility ", 5000.0),
    map("farro", "Farro Data Center I", None, ["Storm Breaker", "Pyro", "Pyro IV"], Outpost("f3f28c8d-9891-44f2-8c4f-502039645dde"), "", 5000.0),
    map("lazarus", "Lazarus Complex", None, ["Storm Breaker", "Pyro", "Pyro I"], Interior("loc/mod/outpost/ht/set/asd_labresearch_set_01a"), "Lazarus Transport Hub ", 450.0),
    map("lamina-paf", "Lamina PAF-I", None, ["Orbital lasers", "Stanton", "Daymar"], Outpost("245620ae-9574-4f40-8597-0e0230f930a3"), "", 5000.0),
    map("laser-platform", "Lamina OLP", None, ["Orbital lasers", "Stanton", "Above Daymar"], Interior("loc/mod/station/util_a/orbital/layout/util_a_orbital_001_occu_a_final"), "Lamina OLP", 5000.0),
    map("qv-breaker", "QV Breaker Station", None, ["QV stations", "Nyx", "Several in Nyx"], Interior("loc/mod/nyx/station/asteroid_base/rockcrack_int/rockcrack_int_001"), "QV Breaker Station", 3000.0),
    map("qv-extraction", "QV Extraction Station", None, ["QV stations", "Nyx", "Several in Nyx"], Interior("loc/mod/nyx/asteroid_base/tsg/set/ab_tsg_set"), "", 7000.0),
    map("thaquray", "Security Post Thaquray", None, ["Bunkers", "Stanton", "Daymar"], Outpost("eeeca6fc-5eb4-4d41-8d5c-bcdfae0be0b7"), "", 150.0),
    map("golden-riviera", "The Golden Riviera", None, ["Settlements", "Pyro", "Bloom"], Outpost("0d636f4c-c113-4622-9848-b824f5270eb7"), "", 400.0),
    map("grim-hex", "Grim HEX", None, ["Stations and outposts", "Stanton", "Yela"], Interior("station/motel/grimhex_int"), "Grim HEX", 5000.0),
    map("cru-l1", "CRU-L1 Ambitious Dream Station", Some("Concourse"), ["Stations and outposts", "Stanton", "Crusader L1"], Interior("loc/mod/stanton/station/ser/reststop_comm/rs_comm_cru-l1"), "CRU-L1 ", 5000.0),
    map("cru-l1-entrance", "CRU-L1 Ambitious Dream Station", Some("Entrance"), ["Stations and outposts", "Stanton", "Crusader L1"], Interior("loc/mod/stanton/station/ser/reststop_entry/rs_entry_cru-l1"), "CRU-L1 ", 5000.0),
    map("shubin-scd-1", "Shubin Mining Facility SCD-1", None, ["Stations and outposts", "Stanton", "Daymar"], Outpost("dc34b5af-e417-48d2-b47b-98b56eedf0a7"), "", 5000.0),
];

/// The map with this id.
pub fn site(id: &str) -> Option<&'static MapSite> {
    SITES.iter().find(|s| s.id == id)
}

impl MapSite {
    /// Whether this is what a star map entry looks like inside.
    pub fn is_of(&self, guid: &str, name: &str) -> bool {
        matches!(self.from, Outpost(entry) if entry == guid)
            || (!self.inside.is_empty() && name.starts_with(self.inside))
    }

    /// The map itself ([`crate::build`]). `assets` is a live archive.
    pub fn build(&self, assets: &AssetSource) -> anyhow::Result<PlaceMap> {
        crate::build(assets, &self.roots(assets)?, self.reach)
    }

    fn roots(&self, assets: &AssetSource) -> anyhow::Result<Vec<InteriorRoot>> {
        let entry = match self.from {
            Interior(path) => {
                let path = format!("objectcontainers/pu/{path}.socpak");
                return Ok(vec![InteriorRoot::new(path)]);
            }
            Outpost(entry) => entry
                .parse::<Guid>()
                .map_err(|e| anyhow!("{entry} is no GUID: {e}"))?,
        };
        // Outposts stand one level below their system: seconds, not the
        // whole archive.
        let graph = ObjectContainers::systems(assets, 1).context("reading the star systems")?;
        (graph.placements_of(entry).iter())
            .map(|id| (graph.get(*id), graph.interior_roots(*id)))
            .max_by_key(|(_, roots)| roots.len())
            .filter(|(_, roots)| !roots.is_empty())
            .map(|(place, mut roots)| {
                if let Some(at) = place.position() {
                    let turn = place.rotation().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                    let upright = upright(at, turn);
                    for root in &mut roots {
                        root.transform = turned(&upright, &root.transform);
                    }
                }
                roots
            })
            .with_context(|| format!("{} stands nowhere in this build", self.name))
    }
}

type Turn = [[f64; 3]; 3];

/// The smallest turn that stands a place upright. Its own frame can lean a
/// little against the planet its pieces stand level on (Lamina PAF-I by a
/// third of a degree), which over a few hundred metres spreads one level
/// floor over several heights. `at` is its position from the planet's
/// middle, `turn` its rotation there `(w, x, y, z)`.
fn upright(at: [f64; 3], turn: [f64; 4]) -> Turn {
    let far = at.iter().map(|c| c * c).sum::<f64>().sqrt();
    const LEVEL: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if far < 1.0 {
        return LEVEL;
    }
    // Up on the planet, seen in the place's frame: turned back by `turn`.
    let up = at.map(|c| c / far);
    let [w, x, y, z] = turn;
    let axis = [-x, -y, -z];
    let cross = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            a[j] * b[k] - a[k] * b[j]
        })
    };
    let once = cross(axis, up);
    let twice = cross(axis, once);
    let [a, b, c]: [f64; 3] = std::array::from_fn(|i| up[i] + 2.0 * (w * once[i] + twice[i]));
    // A place that lies on its side was built that way.
    if c < 0.9 {
        return LEVEL;
    }
    // Takes (a, b, c) to (0, 0, 1) by the shortest way.
    let k = 1.0 / (1.0 + c);
    [
        [1.0 - a * a * k, -a * b * k, -a],
        [-a * b * k, 1.0 - b * b * k, -b],
        [a, b, c],
    ]
}

fn turned(by: &Turn, m: &Transform) -> Transform {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| by[i][k] * m[k][j]).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_has_an_id_of_its_own_that_makes_a_file_name() {
        let mut ids: Vec<&str> = SITES.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SITES.len());
        for id in ids {
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            assert!(id.chars().all(plain), "{id}");
            assert_eq!(site(id).unwrap().id, id);
        }
        assert!(site("nowhere").is_none());
    }

    #[test]
    fn a_leaning_place_stands_upright() {
        // Half a degree about x, on the planet's north pole.
        let (s, c) = (0.25_f64.to_radians().sin(), 0.25_f64.to_radians().cos());
        let by = upright([0.0, 0.0, 300_000.0], [c, s, 0.0, 0.0]);
        // A piece that is level on the planet, as the place's frame has it.
        let (s, c) = (0.5_f64.to_radians().sin(), 0.5_f64.to_radians().cos());
        let piece = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, c, s, 400.0 * c],
            [0.0, -s, c, -400.0 * s],
        ];
        let level = turned(&by, &piece);
        let want = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 400.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        for (a, b) in level.iter().flatten().zip(want.iter().flatten()) {
            assert!((a - b).abs() < 1e-9, "{level:?}");
        }
        // One that is upright already does not move.
        let still = turned(&upright([0.0, 0.0, 1e5], [1.0, 0.0, 0.0, 0.0]), &want);
        assert_eq!(still, want);
    }

    #[test]
    fn sources_are_well_formed_and_maps_of_one_place_are_told_apart() {
        for s in SITES {
            match s.from {
                Interior(p) => assert!(
                    p == p.to_lowercase() && !p.starts_with('/') && !p.ends_with(".socpak"),
                    "{p}"
                ),
                Outpost(g) => assert!(g.parse::<Guid>().is_ok(), "{g}"),
            }
            let same = SITES
                .iter()
                .filter(|o| (o.name, o.part) == (s.name, s.part));
            assert_eq!(same.count(), 1, "{} {:?}", s.name, s.part);
        }
    }

    #[test]
    fn a_group_stands_together_in_one_system() {
        let mut seen: Vec<(&str, &str)> = SITES.iter().map(|s| (s.group, s.system)).collect();
        seen.dedup();
        let groups: std::collections::HashSet<&str> = seen.iter().map(|(g, _)| *g).collect();
        assert_eq!(groups.len(), seen.len(), "{seen:?}");
    }
}
