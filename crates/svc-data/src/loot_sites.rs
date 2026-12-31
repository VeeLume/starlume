//! Where an item drops, by kind of site: an item drops at hundreds of
//! places, most of them one of many alike (Farro Data Center I to X, the
//! HDRSO outposts on Hurston). Places of one kind in one system are one
//! [`LootSite`], split into the planets and moons they stand on.
//!
//! The kind is read from the place's name, since the game has no field for
//! it. A name no rule knows stays a kind of its own, so a new patch can
//! make the list longer but never wrong.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use sc_holotable::asset::{Guid, RecordCollection};
use sc_holotable::locations::LocationKind;

use crate::cooked::CookedData;
use crate::loot::{LootDrop, LootIndex};
use crate::names::real;

/// Places of one kind in one system, or one place of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct LootSite {
    /// The kind, or the place's own name when the item drops at only one.
    pub name: String,
    /// The [`SiteKind`] it is of: its name and system.
    pub kind: String,
    pub system: String,
    pub places: u32,
    /// Their `StarMapObject` GUIDs.
    pub guids: Vec<String>,
    /// The planet or moon all of them stand on, else their system.
    pub at: String,
    /// `at` is a planet or moon.
    pub on_body: bool,
    /// The kinds of container that can hold the item, the best chance
    /// first; never empty.
    pub boxes: Vec<SiteBox>,
    /// The same places by where they stand and by chance, best first.
    /// Empty when that says nothing more than the site does.
    pub spots: Vec<LootSpot>,
}

/// One kind of container at a site.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteBox {
    /// The [`LootIndex::containers`] index, when the kind is known.
    pub container: Option<u32>,
    /// The chance one of them yields the item: at the worst of the places
    /// and at the best.
    pub low: f32,
    pub high: f32,
    /// How many of the places have one.
    pub places: u32,
    /// How many spots can hold one, over all the places.
    pub spots: u32,
    /// How many stand there at a time ([`LootAt::boxes`]).
    pub boxes: f32,
}

/// The places of a site at one planet or moon, with one chance.
#[derive(Debug, Clone, PartialEq)]
pub struct LootSpot {
    pub at: String,
    /// What tells them apart ("IX", "BRK-127"), in order.
    pub names: Vec<String>,
    /// How many carry nothing but the site's name.
    pub unmarked: u32,
    pub chance: f32,
}

/// Where any of `guids` drops, the best chance first; among equals a site
/// that is good everywhere before one that is good in a few places.
pub fn loot_sites(loot: &LootIndex, cooked: &CookedData, guids: &[String]) -> Vec<LootSite> {
    let mut best: Best = BTreeMap::new();
    for drop in guids.iter().flat_map(|g| loot.get(g)) {
        for at in &drop.places {
            let fill = Fill {
                container: drop.container,
                chance: drop.chance,
                spots: at.spots,
                boxes: at.boxes,
            };
            let fills = best.entry(at.place).or_default();
            match fills.iter_mut().find(|f| f.container == fill.container) {
                Some(f) if (f.chance, f.spots) < (fill.chance, fill.spots) => *f = fill,
                Some(_) => {}
                None => fills.push(fill),
            }
        }
    }
    if best.is_empty() {
        return Vec::new();
    }
    sites(&sort_out(&places(loot, cooked)), &best)
}

/// A kind of site in one system, with every place of it that has loot.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteKind {
    pub name: String,
    pub system: String,
    /// The planet or moon all of them stand on; empty when there are several.
    pub body: String,
    pub places: u32,
}

/// The best an item does at one kind of site.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiteBest {
    /// The [`LootSites::kinds`] index.
    pub kind: u32,
    pub container: Option<u32>,
    pub chance: f32,
}

/// The kinds of site, worked out once for a list of many items: what
/// [`loot_sites`] says of each, without its places.
pub struct LootSites<'a> {
    loot: &'a LootIndex,
    pub kinds: Vec<SiteKind>,
    /// The kind of each of the loot's places.
    kind_of: Vec<u32>,
}

impl<'a> LootSites<'a> {
    pub fn new(loot: &'a LootIndex, cooked: &CookedData) -> Self {
        let places = places(loot, cooked);
        let (kinds, kind_of) = site_kinds(&sort_out(&places));
        Self {
            loot,
            kinds,
            kind_of,
        }
    }

    /// Where any of `guids` drops, ordered as [`loot_sites`] orders it.
    pub fn best(&self, guids: &[String]) -> Vec<SiteBest> {
        best_of(&self.kind_of, guids.iter().flat_map(|g| self.loot.get(g)))
    }
}

/// The kinds by name and system, and the kind of each place.
fn site_kinds(sorted: &[Sorted]) -> (Vec<SiteKind>, Vec<u32>) {
    let mut by_kind: BTreeMap<(&str, &str), Vec<&Sorted>> = BTreeMap::new();
    for s in sorted {
        by_kind.entry((&s.site, s.system)).or_default().push(s);
    }
    let kind_of = sorted
        .iter()
        .map(|s| by_kind.range(..(&*s.site, s.system)).count() as u32)
        .collect();
    let kinds = by_kind
        .iter()
        .map(|((name, system), places)| {
            let first = places[0];
            let same = first.on_body && places.iter().all(|p| p.at == first.at);
            SiteKind {
                name: (*name).to_owned(),
                system: (*system).to_owned(),
                body: if same { first.at } else { "" }.to_owned(),
                places: places.len() as u32,
            }
        })
        .collect();
    (kinds, kind_of)
}

fn best_of<'a>(kind_of: &[u32], drops: impl Iterator<Item = &'a LootDrop>) -> Vec<SiteBest> {
    let mut by_box: HashMap<(u32, Option<u32>), SiteBox> = HashMap::new();
    for drop in drops {
        for at in &drop.places {
            let b = by_box
                .entry((kind_of[at.place as usize], drop.container))
                .or_insert(SiteBox {
                    container: drop.container,
                    low: drop.chance,
                    high: drop.chance,
                    places: 0,
                    spots: 0,
                    boxes: 0.0,
                });
            b.low = b.low.min(drop.chance);
            b.high = b.high.max(drop.chance);
            b.boxes += at.boxes;
        }
    }
    let mut all: Vec<(u32, SiteBox)> = by_box.into_iter().map(|((k, _), b)| (k, b)).collect();
    all.sort_by_key(|(kind, b)| (rank(b), *kind, b.container));
    let mut seen = HashSet::new();
    all.into_iter()
        .filter(|(kind, _)| seen.insert(*kind))
        .map(|(kind, b)| SiteBest {
            kind,
            container: b.container,
            chance: b.high,
        })
        .collect()
}

fn places(loot: &LootIndex, cooked: &CookedData) -> Vec<Place> {
    loot.places
        .iter()
        .map(|p| Place::of(cooked, &p.guid, &p.name))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaceKind {
    Body,
    Outpost,
    Other,
}

impl PlaceKind {
    fn of(kind: &LocationKind) -> Self {
        match kind {
            LocationKind::Planet | LocationKind::Moon => Self::Body,
            LocationKind::Outpost
            | LocationKind::OutpostInvalidQt
            | LocationKind::OutpostOnInteraction => Self::Outpost,
            _ => Self::Other,
        }
    }
}

/// A place with loot and where it stands.
struct Place {
    guid: String,
    name: String,
    kind: PlaceKind,
    /// What it lies in, nearest first; empty for a place in no system.
    parents: Vec<(String, PlaceKind)>,
}

impl Place {
    fn of(cooked: &CookedData, guid: &str, name: &str) -> Self {
        let locations = cooked.holotable.locations.as_ref();
        let found = guid
            .parse::<Guid>()
            .ok()
            .and_then(|g| Some((locations?, locations?.get(&g)?)));
        Self {
            guid: guid.to_owned(),
            name: name.trim_matches('"').to_owned(),
            kind: found.map_or(PlaceKind::Other, |(_, l)| PlaceKind::of(&l.kind)),
            parents: found
                .map(|(all, l)| {
                    all.ancestors(&l.guid)
                        .filter_map(|a| {
                            let name = a.display_name(&cooked.locale).and_then(real)?;
                            Some((name.to_owned(), PlaceKind::of(&a.kind)))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// A place under its kind of site.
struct Sorted<'a> {
    place: &'a Place,
    site: String,
    /// What tells it apart from the others of its kind; empty: nothing.
    mark: String,
    system: &'a str,
    at: &'a str,
    on_body: bool,
}

/// Every place with loot under its kind of site. All of them together, so
/// a kind does not depend on the item that is open.
fn sort_out(places: &[Place]) -> Vec<Sorted<'_>> {
    let mut out: Vec<Sorted> = places
        .iter()
        .map(|place| {
            let (site, mark) = match place.kind {
                PlaceKind::Body => ("Planets and moons".to_owned(), place.name.clone()),
                _ => kind_of(&place.name),
            };
            let nearest = place.parents.first();
            Sorted {
                site,
                mark,
                system: place.parents.last().map_or(&place.name, |p| &p.0),
                at: nearest.map_or(&place.name, |p| &p.0),
                on_body: nearest.is_some_and(|p| p.1 == PlaceKind::Body),
                place,
            }
        })
        .collect();
    let mut alike: HashMap<(String, &str), usize> = HashMap::new();
    for s in &out {
        *alike.entry((s.site.clone(), s.system)).or_default() += 1;
    }
    for s in &mut out {
        // One of a kind: an outpost joins its system's others, a station
        // keeps its name.
        if s.place.kind != PlaceKind::Body && alike[&(s.site.clone(), s.system)] == 1 {
            s.mark = s.place.name.clone();
            s.site = match s.place.kind {
                PlaceKind::Outpost => format!("{} outposts", s.system),
                _ => s.place.name.clone(),
            };
        }
    }
    out
}

/// Kinds whose places differ in the middle or at the start of the name:
/// what they start with, what they end with, what the kind is called.
const KINDS: &[(&str, &str, &str)] = &[
    ("Security Post ", "", "Security Post"),
    ("Lazarus Complex ", "", "Lazarus Complex"),
    ("Lazarus Transport Hub ", "", "Lazarus Transport Hub"),
    ("Rayari ", " Research Outpost", "Rayari Research Outpost"),
    (
        "Greycat Stanton ",
        " Production Complex",
        "Greycat Production Complex",
    ),
    ("", " Aid Shelter", "Emergency shelters"),
    ("", " Emergency Shelter", "Emergency shelters"),
    ("", " PAF", "PAF sites"),
    ("", " OLP", "OLP sites"),
];

/// The kind of site a name says it is, and what is left of the name.
fn kind_of(name: &str) -> (String, String) {
    // A remark in brackets ("(Offline)") stays with the mark.
    let (plain, remark) = match name.find(" (") {
        Some(i) if name.ends_with(')') => name.split_at(i),
        _ => (name, ""),
    };
    let (stem, code) = split_code(plain);
    for (start, end, kind) in KINDS {
        let rest = stem.strip_prefix(start).and_then(|s| s.strip_suffix(end));
        if let Some(rest) = rest.filter(|r| !r.is_empty()) {
            return ((*kind).to_owned(), format!("{rest}{code}{remark}"));
        }
    }
    // "HDRSO-Malloy", "RAB-ALPHA": a maker's or gang's mark, then a name.
    if let Some((mark, rest)) = stem.split_once('-')
        && mark.len() > 1
        && mark.bytes().all(|b| b.is_ascii_uppercase())
        && rest.starts_with(|c: char| c.is_ascii_uppercase())
    {
        return (format!("{mark} sites"), format!("{rest}{code}{remark}"));
    }
    let mark = format!("{}{remark}", code.trim_start_matches([' ', '-']));
    (stem.to_owned(), mark.trim_start().to_owned())
}

/// A name without the code at its end, and that code with what joins it:
/// "Onyx Facility" and " S1A1", "Phoenix" and "-III".
fn split_code(name: &str) -> (&str, &str) {
    if let Some(i) = name.rfind(' ')
        && is_code(&name[i + 1..])
    {
        return name.split_at(i);
    }
    match name.rfind('-') {
        Some(i) if i > 0 && is_short(&name[i + 1..]) => name.split_at(i),
        _ => (name, ""),
    }
}

/// A word that numbers a place: "066", "SMCa-8", "KH3-AAE-L", "IX".
fn is_code(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_digit())
        || roman(word).is_some()
        || (word.matches('-').count() > 1 && !word.bytes().any(|b| b.is_ascii_lowercase()))
}

/// What follows a hyphen as a number: "III", "B".
fn is_short(word: &str) -> bool {
    roman(word).is_some() || (word.len() == 1 && word.as_bytes()[0].is_ascii_uppercase())
}

/// A Roman numeral up to 39; places are numbered no higher.
fn roman(word: &str) -> Option<u32> {
    const ONES: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    let tens = word.bytes().take_while(|b| *b == b'X').count();
    let ones = ONES.iter().position(|o| *o == &word[tens..])?;
    (tens < 4 && !word.is_empty()).then_some((tens * 10 + ones) as u32)
}

/// Orders marks as a player counts: IX after V, S1A10 after S1A9.
fn count_key(mark: &str) -> Vec<(u8, u32, String)> {
    let mut out = Vec::new();
    for word in mark.split([' ', '-']) {
        if let Some(n) = roman(word) {
            out.push((0, n, String::new()));
            continue;
        }
        let mut rest = word;
        while let Some(first) = rest.chars().next() {
            let digit = first.is_ascii_digit();
            let end = rest
                .find(|c: char| c.is_ascii_digit() != digit)
                .unwrap_or(rest.len());
            let (part, tail) = rest.split_at(end);
            out.push(match part.parse() {
                Ok(n) => (0, n, String::new()),
                Err(_) => (1, 0, part.to_lowercase()),
            });
            rest = tail;
        }
    }
    out
}

/// A chance as finely as it is shown, so two that read alike are one.
fn shown(chance: f32) -> u32 {
    (chance * 1000.0).round() as u32
}

/// One kind of container at one place.
#[derive(Debug, Clone, Copy)]
struct Fill {
    container: Option<u32>,
    chance: f32,
    spots: u32,
    boxes: f32,
}

/// An item's places, each with every kind of container that can hold it.
type Best = BTreeMap<u32, Vec<Fill>>;

/// A place an item drops at and its containers.
type Found<'a> = (&'a Sorted<'a>, &'a [Fill]);

/// The sites of one item.
fn sites(sorted: &[Sorted], best: &Best) -> Vec<LootSite> {
    let mut by_site: BTreeMap<(&str, &str), Vec<Found>> = BTreeMap::new();
    for (&place, fills) in best {
        let s = &sorted[place as usize];
        by_site
            .entry((&s.site, s.system))
            .or_default()
            .push((s, fills));
    }
    let mut out: Vec<LootSite> = by_site
        .into_iter()
        .map(|((site, system), places)| one_site(site, system, &places))
        .collect();
    out.sort_by_key(|s| rank(&s.boxes[0]));
    out
}

/// The best chance first; among equals the one as good everywhere, then the
/// one there are more of.
fn rank(b: &SiteBox) -> (Reverse<u32>, Reverse<u32>, Reverse<u32>) {
    (
        Reverse(shown(b.high)),
        Reverse(shown(b.low)),
        Reverse((b.boxes * 100.0).round() as u32),
    )
}

/// The kinds of container at a site's places, best first.
fn boxes(places: &[Found]) -> Vec<SiteBox> {
    let mut by_kind: BTreeMap<Option<u32>, SiteBox> = BTreeMap::new();
    for fill in places.iter().flat_map(|p| p.1) {
        let b = by_kind.entry(fill.container).or_insert(SiteBox {
            container: fill.container,
            low: fill.chance,
            high: fill.chance,
            places: 0,
            spots: 0,
            boxes: 0.0,
        });
        b.low = b.low.min(fill.chance);
        b.high = b.high.max(fill.chance);
        b.places += 1;
        b.spots += fill.spots;
        b.boxes += fill.boxes;
    }
    let mut out: Vec<SiteBox> = by_kind.into_values().collect();
    out.sort_by_key(rank);
    out
}

fn one_site(site: &str, system: &str, places: &[Found]) -> LootSite {
    let first = places[0].0;
    let same = places.iter().all(|(s, ..)| s.at == first.at);
    let mut spots: BTreeMap<(Reverse<u32>, &str), LootSpot> = BTreeMap::new();
    for &(s, fills) in places {
        // A place shows its best container; the site has the others.
        let chance = fills.iter().map(|f| f.chance).fold(0.0, f32::max);
        let spot = spots
            .entry((Reverse(shown(chance)), s.at))
            .or_insert_with(|| LootSpot {
                at: s.at.to_owned(),
                names: Vec::new(),
                unmarked: 0,
                chance,
            });
        if s.mark.is_empty() {
            spot.unmarked += 1;
        } else {
            spot.names.push(s.mark.clone());
        }
    }
    let mut spots: Vec<LootSpot> = spots.into_values().collect();
    for spot in &mut spots {
        spot.names.sort_by_cached_key(|n| count_key(n));
    }
    if places.len() == 1 || (spots.len() == 1 && spots[0].names.is_empty()) {
        spots.clear();
    }
    LootSite {
        name: match places {
            [(only, ..)] => only.place.name.clone(),
            _ => site.to_owned(),
        },
        kind: site.to_owned(),
        system: system.to_owned(),
        places: places.len() as u32,
        guids: places.iter().map(|(s, _)| s.place.guid.clone()).collect(),
        at: if same { first.at } else { system }.to_owned(),
        on_body: same && first.on_body,
        boxes: boxes(places),
        spots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::LootAt;

    fn kind(name: &str) -> (String, String) {
        kind_of(name)
    }

    #[test]
    fn a_name_says_its_kind() {
        for (name, site, mark) in [
            ("Farro Data Center IX", "Farro Data Center", "IX"),
            ("QV Breaker Station", "QV Breaker Station", ""),
            (
                "QV Breaker Station BRK-127",
                "QV Breaker Station",
                "BRK-127",
            ),
            ("Onyx Facility S1A10", "Onyx Facility", "S1A10"),
            ("MT DataCenter KH3-AAE-L", "MT DataCenter", "KH3-AAE-L"),
            (
                "MT DataCenter L8P-JUC-8 (Offline)",
                "MT DataCenter",
                "L8P-JUC-8 (Offline)",
            ),
            (
                "Shubin Mining Facility SMCa-8",
                "Shubin Mining Facility",
                "SMCa-8",
            ),
            ("Security Post Moluto", "Security Post", "Moluto"),
            ("HDRSO-Malloy", "HDRSO sites", "Malloy"),
            ("RAB-ALPHA", "RAB sites", "ALPHA"),
            ("NT-999-XV", "NT-999", "XV"),
            (
                "Lazarus Complex Phoenix-III",
                "Lazarus Complex",
                "Phoenix-III",
            ),
            ("Ruptura PAF-II", "PAF sites", "Ruptura-II"),
            ("Vivere OLP", "OLP sites", "Vivere"),
            ("Wolf Point Aid Shelter", "Emergency shelters", "Wolf Point"),
            (
                "Greycat Stanton IV Production Complex-A",
                "Greycat Production Complex",
                "IV-A",
            ),
            ("Brio's Breaker Yard", "Brio's Breaker Yard", ""),
            ("Checkmate", "Checkmate", ""),
        ] {
            assert_eq!(kind(name), (site.into(), mark.into()), "{name}");
        }
    }

    #[test]
    fn marks_count_as_a_player_does() {
        let mut marks = ["X", "IX", "II", "V"];
        marks.sort_by_key(|m| count_key(m));
        assert_eq!(marks, ["II", "V", "IX", "X"]);
        let mut marks = ["S1A10", "S1A9", "S1A1"];
        marks.sort_by_key(|m| count_key(m));
        assert_eq!(marks, ["S1A1", "S1A9", "S1A10"]);
    }

    fn place(name: &str, kind: PlaceKind, body: Option<&str>, system: &str) -> Place {
        let mut parents: Vec<_> = body
            .map(|b| (b.into(), PlaceKind::Body))
            .into_iter()
            .collect();
        parents.push((system.into(), PlaceKind::Other));
        Place {
            guid: format!("{name}-guid"),
            name: name.into(),
            kind,
            parents,
        }
    }

    #[test]
    fn places_of_one_kind_are_one_site() {
        use PlaceKind::{Other, Outpost};
        let places = [
            place("Farro Data Center II", Outpost, Some("Pyro IV"), "Pyro"),
            place("Farro Data Center I", Outpost, Some("Pyro IV"), "Pyro"),
            place("Security Post Moluto", Outpost, Some("Daymar"), "Stanton"),
            place("Security Post Kareah", Outpost, Some("Cellin"), "Stanton"),
            place("QV Extraction Station", Other, None, "Nyx"),
            place("QV Extraction Station", Other, None, "Nyx"),
            place("Checkmate", Other, None, "Pyro"),
            place("Rustville", Outpost, Some("Pyro I"), "Pyro"),
            place("Ashland", Outpost, Some("Ignis"), "Pyro"),
        ];
        let best = only(&[
            (0, (0.024, 1)),
            (1, (0.024, 1)),
            (2, (0.14, 10)),
            (3, (0.014, 100)),
            (4, (0.01, 4)),
            (5, (0.01, 4)),
            (6, (0.14, 5)),
            (7, (0.001, 1)),
        ]);
        let sites = sites(&sort_out(&places), &best);
        let read: Vec<(&str, u32, &str, bool, u32, usize)> = sites
            .iter()
            .map(|s| {
                (
                    &*s.name,
                    s.places,
                    &*s.at,
                    s.on_body,
                    s.boxes[0].spots,
                    s.spots.len(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                // The same best chance: the one that is as good everywhere
                // comes first.
                ("Checkmate", 1, "Pyro", false, 5, 0),
                ("Security Post", 2, "Stanton", false, 110, 2),
                ("Farro Data Center", 2, "Pyro IV", true, 2, 1),
                // Nothing tells them apart: nothing to open.
                ("QV Extraction Station", 2, "Nyx", false, 8, 0),
                // Alone here, so by its own name.
                ("Rustville", 1, "Pyro I", true, 1, 0),
            ]
        );
        assert_eq!(sites[0].guids, ["Checkmate-guid"]);
        assert_eq!(sites[2].guids.len(), 2);
        assert_eq!(sites[2].spots[0].names, ["I", "II"]);
        let posts: Vec<(&str, f32)> = sites[1].spots.iter().map(|s| (&*s.at, s.chance)).collect();
        assert_eq!(posts, [("Daymar", 0.14), ("Cellin", 0.014)]);
        assert_eq!(
            (sites[1].boxes[0].low, sites[1].boxes[0].high),
            (0.014, 0.14)
        );
    }

    /// Places with one kind of container each.
    fn only(places: &[(u32, (f32, u32))]) -> Best {
        let fill = |(chance, spots)| Fill {
            container: None,
            chance,
            spots,
            boxes: spots as f32,
        };
        places.iter().map(|&(p, f)| (p, vec![fill(f)])).collect()
    }

    #[test]
    fn a_site_lists_its_boxes_best_first() {
        let places = [
            place("Checkmate", PlaceKind::Other, None, "Pyro"),
            place("Orbituary", PlaceKind::Other, None, "Pyro"),
        ];
        let fill = |container, chance, spots| Fill {
            container: Some(container),
            chance,
            spots,
            boxes: spots as f32 / 12.0,
        };
        let best = Best::from([
            (0, vec![fill(1, 0.018, 217), fill(0, 0.73, 36)]),
            (1, vec![fill(0, 0.73, 12)]),
        ]);
        let sites = sites(&sort_out(&places), &best);
        // The best box leads, however many of the others there are.
        let read: Vec<Vec<(Option<u32>, u32)>> = sites
            .iter()
            .map(|s| s.boxes.iter().map(|b| (b.container, b.spots)).collect())
            .collect();
        assert_eq!(
            read,
            [vec![(Some(0), 36), (Some(1), 217)], vec![(Some(0), 12)]]
        );
    }

    #[test]
    fn a_list_knows_the_kinds_and_the_best_of_each() {
        use PlaceKind::{Other, Outpost};
        let places = [
            place("Farro Data Center II", Outpost, Some("Pyro IV"), "Pyro"),
            place("Farro Data Center I", Outpost, Some("Pyro IV"), "Pyro"),
            place("Checkmate", Other, None, "Pyro"),
            place("Security Post Moluto", Outpost, Some("Daymar"), "Stanton"),
            place("Security Post Kareah", Outpost, Some("Cellin"), "Stanton"),
        ];
        let sorted = sort_out(&places);
        let (kinds, kind_of) = site_kinds(&sorted);
        let read: Vec<(&str, &str, &str, u32)> = kinds
            .iter()
            .map(|k| (&*k.name, &*k.system, &*k.body, k.places))
            .collect();
        assert_eq!(
            read,
            [
                ("Checkmate", "Pyro", "", 1),
                ("Farro Data Center", "Pyro", "Pyro IV", 2),
                ("Security Post", "Stanton", "", 2),
            ]
        );
        let drop = |container, chance, at: &[u32]| LootDrop {
            container: Some(container),
            chance,
            places: at
                .iter()
                .map(|&place| LootAt {
                    place,
                    spots: 1,
                    boxes: 1.0,
                })
                .collect(),
        };
        let drops = [
            drop(1, 0.02, &[0, 1, 2]),
            drop(0, 0.14, &[2, 3]),
            drop(0, 0.01, &[4]),
        ];
        let best: Vec<(u32, Option<u32>, f32)> = best_of(&kind_of, drops.iter())
            .iter()
            .map(|b| (b.kind, b.container, b.chance))
            .collect();
        // Checkmate has the chance everywhere, the posts only at one.
        assert_eq!(
            best,
            [(0, Some(0), 0.14), (2, Some(0), 0.14), (1, Some(1), 0.02)]
        );
    }
}
