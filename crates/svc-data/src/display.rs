//! Where the ship is, by the game's own `r_DisplayInfo` overlay: sc-screenscan
//! reads its position lines, the game data says which planet or moon they are
//! on.

use anyhow::Context;
use sc_holotable::asset::{AssetSource, RecordCollection};
use sc_screenscan::read::display::{Body, DisplayReader};
use sc_screenscan::read::image::Frame;

pub use sc_screenscan::read::display::Miss;

use crate::InstallRef;
use crate::cooked::CookedData;

/// The part of the game's window the lines are in, from its top right
/// corner: width and height, px. They have one size at every resolution.
pub const CORNER: (u32, u32) = (440, 128);

/// A position on a planet or moon, as the game shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The body's star map entry.
    pub body: String,
    /// m.
    pub radius: f64,
    /// m from the body's middle, in its own frame.
    pub at: [f64; 3],
}

/// Reads the position out of the window's corner.
pub struct Display {
    reader: DisplayReader,
    ids: Vec<String>,
    bodies: Vec<Body>,
}

impl Display {
    /// Takes the overlay's font from the game files. Blocking.
    pub fn open(install: &InstallRef, cooked: &CookedData) -> anyhow::Result<Self> {
        let assets = AssetSource::open(&install.p4k_path)
            .with_context(|| format!("opening {}", install.p4k_path.display()))?;
        let reader = DisplayReader::from_assets(&assets)?;
        let (ids, bodies) = (cooked.ships.travel.bodies().iter())
            .map(|(_, b)| {
                let body = Body {
                    centre: b.position,
                    radius: b.radius,
                };
                (b.guid.to_string(), body)
            })
            .unzip();
        Ok(Self {
            reader,
            ids,
            bodies,
        })
    }

    /// Tightly packed RGBA of the window's top right corner ([`CORNER`], or
    /// more). `None`: out in space, near no body.
    pub fn read(&self, rgba: &[u8], width: u32, height: u32) -> Result<Option<Seen>, Miss> {
        let frame = Frame::rgba(rgba, width as usize, height as usize).ok_or(Miss::NoLines)?;
        let seen = self.reader.read(&frame, &self.bodies)?.body;
        Ok(seen.map(|on| Seen {
            body: self.ids[on.body].clone(),
            radius: self.bodies[on.body].radius,
            at: on.pos,
        }))
    }
}
