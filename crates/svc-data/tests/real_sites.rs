//! How the parts of outposts stand on the ground, from a real Star Citizen
//! install: on the bare one, on the one places level around them, and on the
//! triangles the map draws of it.
//!
//! ```text
//! STARLUME_REAL_P4K="…\StarCitizen\LIVE\Data.p4k" STARLUME_REAL_CACHE=<folder> \
//!   cargo test -p svc-data --test real_sites -- --ignored --nocapture
//! ```
//!
//! `STARLUME_REAL_CACHE` as for `real_outsides`. `PLACES=Ludlow,Mesa` takes
//! those instead of the usual ones.

use std::time::Instant;

use sc_holotable::asset::{AssetSource, Guid, RecordCollection};
use sc_holotable::locations::{LocationInterior, ObjectContainers};
use sc_holotable::surface::{Ecosystems, Surface};
use svc_data::{DataService, InstallRef};
use svc_maps::Land;

/// On as many bodies.
const PLACES: &str = "Tithonus-III,SCD-1,HDMS-Edmond,Rayari Deltana,HDMS-Perlman,Sunset Mesa,\
                      Golden Riviera,Farro Data Center I";
/// Steps along a side of a square as the page draws it (`draw.ts`).
const STEPS: f64 = 192.0;
/// What stands on the ground does so within this, m.
const ON: f64 = 0.25;
/// Farther from it a part is no neighbour of the ground, m.
const NEAR: f64 = 5.0;
/// From the middle of a pad to where it is measured as well, m.
const PAD: f64 = 12.0;

type V = [f64; 3];

fn dot(a: V, b: V) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// The ground as the page draws it: `HEIGHTS` and `square` in `draw.ts`.
struct Drawn(Land);

impl Drawn {
    /// How high it is there, from the body's middle.
    fn height(&self, p: V) -> f64 {
        let land = &self.0;
        let base = dot(land.at, land.at).sqrt();
        let off: V = std::array::from_fn(|i| p[i] - land.at[i]);
        let q: V = std::array::from_fn(|j| (0..3).map(|i| land.turn[i][j] * off[i]).sum());
        let [x, y] = [q[0], q[1]].map(|c| c * base / (base + q[2]));
        let last = land.spans.len() as i32 - 1;
        let k = ((land.reach / x.abs().max(y.abs()).max(1e-3)).log2().floor() as i32).min(last);
        let reach = land.reach / f64::from(1 << k);
        let step = 2.0 * reach / STEPS;
        let [u, v] = [x, y].map(|c| (c + reach) / step);
        let (a, b) = (u.fract(), v.fract());
        let at = |dx: f64, dy: f64| {
            let [x, y] = [u.floor() + dx, v.floor() + dy].map(|n| n * step - reach);
            self.corner(x, y)
        };
        let mut over = at(0.0, 0.0) * (1.0 - a.max(b)) + at(1.0, 1.0) * a.min(b);
        over += (a - b).abs() * if a > b { at(1.0, 0.0) } else { at(0.0, 1.0) };
        base + over
    }

    fn corner(&self, x: f64, y: f64) -> f64 {
        let last = self.0.spans.len() as f64 - 1.0;
        let t = (self.0.reach / x.abs().max(y.abs()).max(1e-3)).log2();
        let s = (t.fract() / 0.35).min(1.0);
        let t = (t.floor() - 1.0 + s * s * (3.0 - 2.0 * s)).clamp(0.0, last);
        let (k, f) = (t.floor(), t.fract());
        let fine = self.texel(x, y, (k + 1.0).min(last) as usize);
        self.texel(x, y, k as usize) * (1.0 - f) + fine * f
    }

    fn texel(&self, x: f64, y: f64, k: usize) -> f64 {
        let (land, side) = (&self.0, self.0.side as usize);
        let reach = land.reach / f64::from(1 << k);
        let split = |c: f64| {
            let c = ((c / reach + 1.0) / 2.0 * side as f64 - 0.5).clamp(0.0, side as f64 - 1.001);
            (c as usize, c.fract())
        };
        let ((i, a), (j, b)) = (split(x), split(y));
        let at = |di: usize, dj: usize| {
            let n = ((k * side + j + dj) * side + i + di) * 2;
            f64::from(u16::from_le_bytes([land.heights[n], land.heights[n + 1]]))
        };
        let mean = (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b)
            + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b;
        let [low, high] = land.spans[k].map(f64::from);
        low + mean / 65535.0 * (high - low)
    }
}

/// How many are on the ground, and how far the usual one is from it.
fn standing(over: impl Iterator<Item = f64>) -> (usize, f64) {
    let mut far: Vec<f64> = over.map(f64::abs).collect();
    far.sort_unstable_by(f64::total_cmp);
    let on = far.iter().filter(|o| **o < ON).count();
    (on, far.get(far.len() / 2).copied().unwrap_or(f64::NAN))
}

#[test]
#[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K and STARLUME_REAL_CACHE"]
fn outposts_stand_on_the_ground_the_map_draws() {
    let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
    let cache = std::env::var("STARLUME_REAL_CACHE").expect("set STARLUME_REAL_CACHE");
    let version = std::env::var("STARLUME_REAL_VERSION").unwrap_or_else(|_| "real.1".into());
    let only = std::env::var("PLACES").unwrap_or_else(|_| PLACES.into());
    let install = InstallRef {
        channel_key: "live".into(),
        p4k_path: p4k.into(),
        build_id: "None".into(),
        version,
    };
    let service = DataService::new(cache.into());
    let cooked = service.load(&install, |_| {}).expect("read the game data");
    let map = cooked.star_map().map;
    let bodies = cooked.ships.travel.bodies().clone();
    drop(cooked);
    let assets = AssetSource::open(&install.p4k_path).unwrap();
    let ecosystems = Ecosystems::build(&assets).unwrap();
    let graph = ObjectContainers::systems(&assets, 1).unwrap();
    let mut wrong = vec![];
    for p in map.systems.iter().flat_map(|s| &s.places) {
        if !p.outside
            || !only
                .split(',')
                .any(|n| p.name.ends_with(n) || p.name.contains(&format!("{n} ")))
        {
            continue;
        }
        let Some(body) = bodies.values().find(|b| Some(b.guid.to_string()) == p.at) else {
            continue;
        };
        let start = Instant::now();
        let Some(surface) = Surface::read_with_ground_types(&assets, &ecosystems, body).unwrap()
        else {
            continue;
        };
        let read = start.elapsed();
        let entry: Guid = p.id.parse().unwrap();
        let (id, roots) = (graph.placements_of(entry).iter())
            .map(|id| (*id, graph.interior_roots(*id)))
            .max_by_key(|(_, roots)| roots.len())
            .unwrap();
        let (at, [w, x, y, z]) = (
            graph.get(id).position().unwrap(),
            graph.get(id).rotation().unwrap_or([1.0, 0.0, 0.0, 0.0]),
        );
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let put = |q: V| -> V { std::array::from_fn(|i| dot(turn[i], q) + at[i]) };
        let drawn = Drawn(service.land(&install, body, at).unwrap().unwrap());
        // Over the bare ground, the levelled one and the drawn one.
        let over = |q: V| {
            let q = put(q);
            let far = dot(q, q).sqrt();
            let radius = surface.radius();
            [
                far - radius - surface.bare_height(q),
                far - radius - surface.height(q),
                far - drawn.height(q),
            ]
        };
        let site = LocationInterior::read(&assets, &roots, 2_000.0).unwrap();
        eprintln!(
            "{} on {}, its ground read in {read:.1?}, its origin {:.2?} m over it",
            p.name,
            body.short_id(),
            over([0.0; 3]),
        );
        for pad in site
            .entities
            .iter()
            .filter(|e| e.class_name == "LandingArea")
        {
            let m = &pad.transform;
            let spots = (0..9).map(|i| {
                let [x, y] = [i % 3, i / 3].map(|n| f64::from(n - 1) * PAD);
                over(std::array::from_fn(|i| m[i][0] * x + m[i][1] * y + m[i][3]))
            });
            let spots: Vec<[f64; 3]> = spots.collect();
            let range = |k: usize| {
                let all = spots.iter().map(|s| s[k]);
                [
                    all.clone().fold(f64::MAX, f64::min),
                    all.fold(f64::MIN, f64::max),
                ]
            };
            eprintln!(
                "  pad {} {:.0} m off: over the bare ground {:.2?}, the levelled {:.2?}, the drawn {:.2?} m",
                pad.name,
                m[0][3].hypot(m[1][3]),
                range(0),
                range(1),
                range(2),
            );
            let middle = put(m.map(|r| r[3]));
            let open = surface.holes().any(|h| h.holds(surface.ground(middle)));
            if range(2)[0] < -ON && !open {
                wrong.push(format!(
                    "{}: a pad {:.2} m in the ground",
                    p.name,
                    -range(2)[0]
                ));
            }
        }
        let parts: Vec<[f64; 3]> = (site.containers.iter())
            .filter(|c| c.parent.is_some())
            .map(|c| over(c.transform.map(|r| r[3])))
            .filter(|o| o.iter().any(|m| m.abs() < NEAR))
            .collect();
        let of = [0, 1, 2].map(|k| standing(parts.iter().map(|o| o[k])));
        eprintln!(
            "  {} parts by the ground; on it (and the usual one so far off): bare {} ({:.2} m), levelled {} ({:.2} m), drawn {} ({:.2} m)",
            parts.len(),
            of[0].0,
            of[0].1,
            of[1].0,
            of[1].1,
            of[2].0,
            of[2].1,
        );
        let holes = surface.holes().filter(|h| {
            let off: V = std::array::from_fn(|i| h.center[i] - at[i]);
            dot(off, off).sqrt() < 1_500.0 && h.holds(surface.ground(h.center))
        });
        eprintln!("  {} holes in the ground around it", holes.count());
        if of[2].0 < of[0].0 {
            wrong.push(format!(
                "{}: fewer parts on the ground than on the bare one",
                p.name
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
