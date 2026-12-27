//! Floor plans of places, built from the game's own collision shapes.
//!
//! One place in, every floor out: [`build`] reads what stands inside it
//! (sc-holotable's `LocationInterior`), walks the surfaces a person can stand
//! on, cuts the walls 1.3 m above them and puts the doors, rooms and things
//! worth finding on each floor. Nothing is drawn on a pixel grid and nothing
//! is tuned per place; a place that looks wrong is a fault in a rule.
//!
//! No files and no cache here: `svc-data` opens the archive, calls this for
//! one place at a time and saves what comes back. A place holds up to a few
//! GB while it is read, all of it gone when [`build`] returns.
//!
//! | step | module |
//! |---|---|
//! | every collision shape, placed | `site` |
//! | doors, rooms, terminals, by the game's names (`tables`) | `places` |
//! | where one can walk, and the stairs on the way | `walk` |
//! | which walked pieces are one floor | `floors` |
//! | ground, walls, things, labels of a floor | `draw` |
//! | flat shapes: join, cut, grow, distances | `geom` |
//!
//! `outside` is the same place seen from around it, in 3D. `star` is the map
//! above all that: the systems with their bodies and the places to go to, each
//! with the floor plans it has. `ground` is how high the ground of one of those
//! bodies is, of what colour, and where its sea stands: around any point of it,
//! and with `relief` all around the body.

mod draw;
mod floors;
mod geom;
mod ground;
mod model;
mod outside;
mod places;
mod relief;
mod site;
mod sites;
mod star;
mod tables;
mod walk;

use anyhow::{Context, anyhow};
use rayon::prelude::*;
use sc_holotable::asset::AssetSource;
use sc_holotable::locations::{InteriorRoot, LocationInterior};

pub use ground::{Land, Terrain};
pub use model::{
    Door, DoorNeed, Floor, Level, Line, Outline, Place, PlaceKind, PlaceMap, Room, Shape, Stairs,
    Thing, ThingKind, size,
};
pub use outside::{
    OUTSIDE_REV, Outside, OutsideShape, OutsideSpot, PLACED_REV, Placed, SpotKind, SpotSize,
    Stands, build_outside, find_places,
};
pub use relief::{RELIEF_REV, Relief};
pub use sites::{MapSite, SITES, Source, site};
pub use star::{
    OutpostKind, RawBody, RawKind, RawPlace, StarBody, StarIndex, StarKind, StarMap, StarPlace,
    StarSystem,
};

/// Raise it when a map would come out different: a changed rule, name table
/// or format, or an sc-holotable release that changes what stands in a place.
/// Saved maps of another revision are built again.
///
/// rev 1: the first maps, on sc-holotable v0.68.
/// rev 2: shapes stand to the centimetre where sc-holotable v0.72.1 puts them.
pub const MAP_REV: u32 = 2;

/// A floor with less ground than this once drawn says nothing (m²).
const LEAST: f64 = 5.0;

/// The map of what `roots` hold, nothing farther than `reach` metres from
/// their origin. Blocking, some seconds long, on half the processor's cores:
/// the game may be running.
pub fn build(assets: &AssetSource, roots: &[InteriorRoot], reach: f64) -> anyhow::Result<PlaceMap> {
    let interior = LocationInterior::read(assets, roots, reach).context("reading the place")?;
    on_half_the_cores(|| plan(interior, assets))
}

/// Do `work` on half the processor's cores: the game may be running.
fn on_half_the_cores<T: Send>(work: impl FnOnce() -> T + Send) -> anyhow::Result<T> {
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads((cores / 2).max(1))
        .thread_name(|i| format!("starlume-maps-{i}"))
        .build()
        .context("starting the map builder's threads")?;
    // Shapes nobody has seen yet can break a rule: that costs this map, not
    // the app.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pool.install(work)))
        .map_err(|_| anyhow!("the map builder failed on this place"))
}

fn plan(interior: LocationInterior, assets: &AssetSource) -> PlaceMap {
    let unread = interior.unread.len() as u32;
    let site = site::Site::new(interior);
    let places = places::Places::new(&site, assets);
    let seeds = walk::seeds(&site, &places);
    let mut walk = walk::Walk::new(&site, &places);
    let pieces = walk.both(&seeds);
    let storeys = floors::floors(&pieces, &seeds);
    let mut floors: Vec<draw::Floor> = storeys
        .par_iter()
        .map(|s| draw::draw(&site, &walk, &pieces, s))
        .filter(|f| f.ground.size > LEAST)
        .collect();
    let lost = draw::furnish(&mut floors, &places);
    tracing::debug!(
        shapes = site.solids.len(),
        floors = floors.len(),
        unread,
        lost = lost.len(),
        "built a map"
    );
    PlaceMap {
        floors: floors.iter().map(draw::Floor::finish).collect(),
        unread,
    }
}
