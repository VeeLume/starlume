//! A finished map: what the app saves, sends to a page and draws.
//!
//! Lengths are metres and heights are metres in the place's own frame, z up.
//! Outlines are whole centimetres, which keeps the saved file small.
use serde::{Deserialize, Serialize};

/// An outline or a hole, in centimetres; the last point joins the first.
pub type Outline = Vec<[i32; 2]>;
/// Any number of shapes, each its outline and then its holes. They never
/// overlap.
pub type Shape = Vec<Vec<Outline>>;
/// From where to where, in centimetres.
pub type Line = [[i32; 2]; 2];

/// Every floor of one place, the largest connected part first and each part
/// from the bottom up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlaceMap {
    pub floors: Vec<Floor>,
    /// Files of the place the reader could not read: what they hold is
    /// missing from the map.
    pub unread: u32,
}

/// One floor, ready to draw from the ground up in the order of its fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Floor {
    /// Floors with the same number are connected on foot; another number is
    /// a part one reaches by lift or by ship.
    pub part: u32,
    /// The height most of it lies at.
    pub z: f32,
    pub ground: Shape,
    /// The same ground split by height, lowest first, so that a sunken
    /// centre or a raised platform shows.
    pub levels: Vec<Level>,
    pub walls: Shape,
    /// What stands on the floor and is lower than a wall.
    pub things: Vec<Thing>,
    pub stairs: Vec<Stairs>,
    pub doors: Vec<Door>,
    pub rooms: Vec<Room>,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Level {
    pub z: f32,
    pub shape: Shape,
}

/// What a part is, by its file's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ThingKind {
    Rubble,
    Stair,
    Rail,
    Door,
    Wall,
    Ceiling,
    Floor,
    Prop,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Thing {
    pub kind: ThingKind,
    pub shape: Shape,
}

/// A flight of stairs, on the floor it starts on and on the one it leads to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stairs {
    pub bottom: f32,
    pub top: f32,
    pub steps: Vec<Level>,
    /// The front edge of every step, where no wall covers it.
    pub edges: Vec<Line>,
    /// The way up, from the lowest step to the highest; `None` where the
    /// flight turns.
    pub way: Option<Line>,
}

/// What opens a door that is not simply open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum DoorNeed {
    Blue,
    Red,
    Yellow,
    Fuse,
    Timer,
    Key,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Door {
    pub z: f32,
    /// The opening, from wall to wall.
    pub line: Line,
    pub needs: Option<DoorNeed>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Room {
    pub name: String,
    /// The middle of its widest spot, where a label fits.
    pub at: [i32; 2],
    /// Square metres.
    pub size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    CardRed,
    CardBlue,
    Board,
    Fuse,
    Fusebox,
    Safe,
    Loot,
    Terminal,
    Server,
    Lever,
    Part,
    Blade,
    Laptop,
    Lift,
    Entrance,
    Exit,
    Bed,
    Repair,
    Ladder,
}

/// Something worth finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Place {
    pub kind: PlaceKind,
    pub name: String,
    pub at: [i32; 2],
    pub z: f32,
}

impl PlaceMap {
    /// Square metres of floor in all.
    pub fn ground(&self) -> f64 {
        self.floors.iter().map(|f| size(&f.ground)).sum()
    }
}

/// Square metres of a shape, its holes taken out.
pub fn size(shape: &Shape) -> f64 {
    let ring = |r: &Outline| -> i64 {
        (r.iter().zip(r.iter().cycle().skip(1)))
            .map(|(a, b)| i64::from(a[0]) * i64::from(b[1]) - i64::from(b[0]) * i64::from(a[1]))
            .sum::<i64>()
            .abs()
    };
    let twice: i64 = shape
        .iter()
        .map(|s| s.first().map_or(0, ring) - s.iter().skip(1).map(ring).sum::<i64>())
        .sum();
    twice as f64 / 2e4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_is_taken_out() {
        let square = |o: i32, s: i32| vec![[o, o], [o + s, o], [o + s, o + s], [o, o + s]];
        let shape: Shape = vec![vec![square(0, 400), square(100, 200)]];
        assert_eq!(size(&shape), 12.0);
        assert_eq!(size(&vec![]), 0.0);
    }
}
