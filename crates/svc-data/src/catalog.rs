//! The item catalog: what a player can hold, wear or fit, as the Items page
//! lists it. Reference framework (CONTRIBUTING module rule 4), read from the
//! cooked data when the page asks, so nothing of it is kept or cooked apart.
//!
//! Two folds make the list readable. Records that share type, size and
//! display name are one entry ([`CatalogItem::guids`]): the game ships the
//! same item several times, and a player can't tell them apart. Colourways
//! of one armour piece, garment or gun are one family: 626 helmets with a
//! known source are 161 different ones (LIVE 5.0.0).
//!
//! Where an item comes from is not here: prices live in `svc-uex`, and the
//! shell joins them with the recipes, the missions and the loot.

use std::collections::{BTreeMap, HashMap};

use sc_holotable::asset::RecordCollection;

use crate::blueprints::{BlueprintIndex, Signals, group_families};
use crate::cooked::CookedData;
use crate::loot::LootIndex;

/// Which items of a type the catalog lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listed {
    /// All of them; one without a source reads "No known source".
    All,
    /// Only those with a source: the rest are parts fixed to one ship.
    WithSource,
}

/// The item types the catalog lists.
const TYPES: &[(&str, Listed)] = &[
    ("Shield", Listed::All),
    ("PowerPlant", Listed::All),
    ("Cooler", Listed::All),
    ("QuantumDrive", Listed::All),
    ("JumpDrive", Listed::WithSource),
    ("Radar", Listed::All),
    ("WeaponGun", Listed::All),
    ("Turret", Listed::WithSource),
    ("Missile", Listed::All),
    ("MissileLauncher", Listed::WithSource),
    ("Bomb", Listed::WithSource),
    ("WeaponMining", Listed::All),
    ("MiningModifier", Listed::WithSource),
    ("TractorBeam", Listed::WithSource),
    ("SalvageHead", Listed::WithSource),
    ("SalvageModifier", Listed::WithSource),
    ("Char_Armor_Helmet", Listed::All),
    ("Char_Armor_Torso", Listed::All),
    ("Char_Armor_Arms", Listed::All),
    ("Char_Armor_Legs", Listed::All),
    ("Char_Armor_Backpack", Listed::All),
    ("Char_Armor_Undersuit", Listed::All),
    ("WeaponPersonal", Listed::All),
    ("WeaponAttachment", Listed::All),
    ("Gadget", Listed::All),
    ("Char_Clothing_Hat", Listed::All),
    ("Char_Accessory_Eyes", Listed::WithSource),
    ("Char_Clothing_Torso_0", Listed::All),
    ("Char_Clothing_Torso_1", Listed::All),
    ("Char_Clothing_Hands", Listed::All),
    ("Char_Clothing_Legs", Listed::All),
    ("Char_Clothing_Feet", Listed::All),
    ("Food", Listed::All),
    ("Drink", Listed::All),
    ("FPS_Consumable", Listed::All),
];

/// Whether and how the catalog lists `item_type`.
pub fn listed(item_type: &str) -> Option<Listed> {
    TYPES
        .iter()
        .find(|(t, _)| *t == item_type)
        .map(|(_, how)| *how)
}

/// Types whose colourways fold into one row. Everything else of the same
/// record stem is a different item (three sizes of one drive).
fn folds(item_type: &str) -> bool {
    item_type.starts_with("Char_") || item_type == "WeaponPersonal"
}

/// One entry of the catalog.
#[derive(Debug, Clone, PartialEq)]
pub struct CatalogItem {
    /// Every record that is this item, ascending.
    pub guids: Vec<String>,
    pub name: String,
    pub item_type: String,
    /// 1 (A) to 4 (D) on ship parts; 0 without one.
    pub grade: i32,
    pub maker: Option<String>,
    /// What tells its kind apart: a size, an armour class, a weapon type.
    pub stat: Option<String>,
    /// What stands under the stat: a class, a damage reduction.
    pub note: Option<String>,
    /// The family it folds into: its first member's GUID.
    pub family: String,
    pub family_name: String,
    /// What sets it apart in its family ("Dark Green"); `None` for the
    /// plain one and for a family of one.
    pub label: Option<String>,
    /// The blueprint that makes it, and that blueprint's family in the
    /// crafting catalog.
    pub blueprint: Option<(String, String)>,
}

/// One labelled fact of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogFact {
    pub label: &'static str,
    pub value: String,
}

/// A place an item can drop at.
#[derive(Debug, Clone, PartialEq)]
pub struct LootAt {
    pub place: String,
    /// Containers there with the most likely fill.
    pub containers: u32,
    /// The chance one of them yields it.
    pub chance: f32,
}

/// Display text on one line: names carry stray line breaks and spaces.
pub(crate) fn one_line(text: &str) -> String {
    text.replace("\\n", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A name a player would read: not a placeholder, not an unresolved key.
pub(crate) fn readable(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('@')
        && !name.starts_with("PH - ")
        && !name.to_uppercase().contains("PLACEHOLDER")
        && !(name.contains('_') && !name.contains(' '))
}

/// The `Key: value` lines a description opens with, by key.
fn described(description: &str) -> BTreeMap<&str, &str> {
    description
        .split("\\n")
        .flat_map(str::lines)
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            let (key, value) = (key.trim(), value.trim());
            let is_key = key.len() <= 25
                && key.starts_with(|c: char| c.is_ascii_uppercase())
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '.'));
            (is_key && !value.is_empty()).then_some((key, value))
        })
        .collect()
}

/// A record name without its colourway numbers. Unlike the crafting
/// catalog's stem this takes one number too: the type guards it here.
fn stem(record: &str) -> &str {
    let mut name = record
        .strip_prefix("EntityClassDefinition.")
        .unwrap_or(record);
    for _ in 0..2 {
        match name.rsplit_once('_') {
            Some((rest, n)) if n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()) => name = rest,
            _ => break,
        }
    }
    name
}

/// The mounts a gun has: "Optics (S1), Barrel (N/A)" names one it hasn't.
fn mounts(text: &str) -> Option<String> {
    let has: Vec<&str> = text.split(", ").filter(|m| !m.contains("(N/A)")).collect();
    (!has.is_empty()).then(|| has.join(", "))
}

/// What an item is read from, before the folds.
struct Facts<'a> {
    item_type: &'a str,
    sub_type: &'a str,
    size: i32,
    grade: i32,
    /// From its blueprint, else its description.
    class: Option<&'a str>,
    maker: Option<&'a str>,
    text: BTreeMap<&'a str, &'a str>,
}

impl<'a> Facts<'a> {
    fn get(&self, key: &str) -> Option<&'a str> {
        self.text.get(key).copied()
    }

    /// Size 0 is a real one: snub fighters and the small ground vehicles.
    fn sized(&self) -> Option<String> {
        (self.size >= 0).then(|| format!("S{}", self.size))
    }

    /// The armour class: the sub type, else the backpack's "Light Backpack".
    fn armour_class(&self) -> Option<String> {
        if let "Light" | "Medium" | "Heavy" = self.sub_type {
            return Some(self.sub_type.to_owned());
        }
        let kind = self.get("Item Type")?;
        ["Light", "Medium", "Heavy"]
            .into_iter()
            .find(|c| kind.starts_with(c))
            .map(str::to_owned)
    }

    fn attachment(&self) -> String {
        match self.sub_type {
            "IronSight" => "Optic",
            "BottomAttachment" => "Underbarrel",
            other => other,
        }
        .to_owned()
    }

    /// The list's column: what tells the kind apart, and what stands under it.
    fn column(&self) -> (Option<String>, Option<String>) {
        let owned = |s: &str| s.to_owned();
        match self.item_type {
            "Char_Armor_Helmet"
            | "Char_Armor_Torso"
            | "Char_Armor_Arms"
            | "Char_Armor_Legs"
            | "Char_Armor_Undersuit" => (
                self.armour_class(),
                self.get("Damage Reduction")
                    .map(|r| format!("{r} reduction")),
            ),
            "Char_Armor_Backpack" => (
                self.armour_class(),
                self.get("Carrying Capacity").map(owned),
            ),
            "WeaponPersonal" | "Gadget" => (
                self.get("Item Type").map(owned),
                // "Energy (Laser)": the bracket is for the opened item.
                self.get("Class")
                    .map(|c| owned(c.split(" (").next().unwrap_or(c))),
            ),
            "WeaponAttachment" => (
                Some(self.attachment()),
                (self.sub_type != "Magazine" && self.size > 0)
                    .then(|| self.sized())
                    .flatten(),
            ),
            "Food" => (
                self.get("NDR").map(owned),
                self.get("NDR").map(|_| owned("NDR")),
            ),
            "Drink" => (
                self.get("HEI").map(owned),
                self.get("HEI").map(|_| owned("HEI")),
            ),
            "FPS_Consumable" => (None, None),
            t if t.starts_with("Char_") => (
                self.get("Carrying Capacity").map(owned),
                self.get("Carrying Capacity").map(|_| owned("storage")),
            ),
            "WeaponGun" | "WeaponMining" => (self.sized(), self.get("Item Type").map(owned)),
            "Missile" => (self.sized(), self.get("Tracking Signal").map(owned)),
            _ => (self.sized(), self.class.map(owned)),
        }
    }

    /// The opened item's facts, most telling first.
    fn list(&self) -> Vec<CatalogFact> {
        let mut out: Vec<CatalogFact> = Vec::new();
        let mut put = |label: &'static str, value: Option<String>| {
            if let Some(value) = value {
                out.push(CatalogFact { label, value });
            }
        };
        let text = |key: &str| self.get(key).map(str::to_owned);
        match self.item_type {
            t if t.starts_with("Char_Armor_") => {
                put("Class", self.armour_class());
                put("Damage reduction", text("Damage Reduction"));
                put("Temperature", text("Temp. Rating"));
                put("Storage", text("Carrying Capacity"));
                put("Backpacks", text("Backpacks"));
            }
            "WeaponPersonal" | "Gadget" => {
                put("Type", text("Item Type"));
                put("Magazine", text("Magazine Size"));
                put("Rate of fire", text("Rate Of Fire"));
                put("Effective range", text("Effective Range"));
                put("Attachments", self.get("Attachments").and_then(mounts));
            }
            "WeaponAttachment" => {
                put("Fits", text("Attachment Point"));
                put("Size", text("Size"));
                put("Capacity", text("Capacity"));
                put("Magnification", text("Magnification"));
            }
            "Food" | "Drink" => {
                put("Food (NDR)", text("NDR"));
                put("Drink (HEI)", text("HEI"));
                put("Effects", text("Effects").or_else(|| text("Effect")));
            }
            t if t.starts_with("Char_") || t == "FPS_Consumable" => {
                put("Storage", text("Carrying Capacity"));
            }
            _ => {
                put("Size", self.sized());
                let grade = match self.grade {
                    1 => Some("A"),
                    2 => Some("B"),
                    3 => Some("C"),
                    4 => Some("D"),
                    _ => None,
                };
                // Weapons all read "A": only graded parts name one.
                if self.text.contains_key("Grade") {
                    put("Grade", grade.map(str::to_owned));
                }
                put("Class", self.class.map(str::to_owned));
                if self.class.is_none() {
                    put("Type", text("Item Type"));
                    put("Tracking", text("Tracking Signal"));
                }
            }
        }
        put("Maker", self.maker.map(str::to_owned));
        out
    }
}

/// One record as the folds see it.
struct Record<'a> {
    guid: String,
    name: String,
    facts: Facts<'a>,
    stem: Option<&'a str>,
    blueprint: Option<(&'a str, &'a str)>,
}

/// Reads items out of the cooked data, with what their blueprints add.
struct Reader<'a> {
    cooked: &'a CookedData,
    by_entity: HashMap<&'a str, &'a crate::BlueprintEntry>,
}

impl<'a> Reader<'a> {
    fn new(cooked: &'a CookedData, blueprints: Option<&'a BlueprintIndex>) -> Self {
        Self {
            cooked,
            by_entity: blueprints
                .into_iter()
                .flat_map(|i| &i.blueprints)
                .filter_map(|b| Some((b.entity_guid.as_deref()?, b)))
                .collect(),
        }
    }

    fn facts(&self, guid: &str, item: &'a sc_holotable::items::Item) -> Facts<'a> {
        let text = item
            .desc_key
            .as_ref()
            .and_then(|k| self.cooked.locale.resolve(k.as_str()))
            .map(described)
            .unwrap_or_default();
        let blueprint = self.by_entity.get(guid);
        Facts {
            item_type: item.item_type.as_dcb_str(),
            sub_type: item.item_sub_type.as_dcb_str(),
            size: item.size,
            grade: item.grade,
            class: blueprint
                .and_then(|b| b.class.as_deref())
                .or_else(|| text.get("Class").copied()),
            maker: blueprint
                .and_then(|b| b.manufacturer.as_deref())
                .or_else(|| text.get("Manufacturer").copied()),
            text,
        }
    }

    fn records(&self) -> Vec<Record<'a>> {
        let Some(items) = self.cooked.holotable.items.as_ref() else {
            return Vec::new();
        };
        let paths = self.cooked.holotable.paths.as_ref();
        let mut out: Vec<Record<'a>> = items
            .iter()
            .filter(|(_, item)| listed(item.item_type.as_dcb_str()).is_some())
            .filter_map(|(guid, item)| {
                let name = one_line(item.display_name(&self.cooked.locale)?);
                if !readable(&name) {
                    return None;
                }
                let id = guid.to_string();
                Some(Record {
                    name,
                    facts: self.facts(&id, item),
                    stem: paths.and_then(|p| p.get(guid)).map(|r| stem(&r.name)),
                    blueprint: self
                        .by_entity
                        .get(id.as_str())
                        .map(|b| (b.guid.as_str(), b.family.as_str())),
                    guid: id,
                })
            })
            .collect();
        out.sort_by(|a, b| a.guid.cmp(&b.guid));
        out
    }
}

/// The words every name starts with and the words every name ends with, by
/// count: "ADP Core" and "ADP Core Dark Green" share two and none.
fn shared_words(names: &[Vec<&str>]) -> (usize, usize) {
    let shortest = names.iter().map(Vec::len).min().unwrap_or(0);
    let first = &names[0];
    let lead = (0..shortest)
        .take_while(|&i| names.iter().all(|n| n[i] == first[i]))
        .count();
    let trail = (0..shortest - lead)
        .take_while(|&i| {
            names
                .iter()
                .all(|n| n[n.len() - 1 - i] == first[first.len() - 1 - i])
        })
        .count();
    (lead, trail)
}

/// A family's name and each member's label, from the members' names. Names
/// that share no word keep their full name as the label, under the shortest.
fn name_family(names: &[&str]) -> (String, Vec<Option<String>>) {
    let words: Vec<Vec<&str>> = names.iter().map(|n| n.split(' ').collect()).collect();
    let (lead, trail) = shared_words(&words);
    if lead + trail == 0 {
        let shortest = names.iter().min_by_key(|n| (n.len(), **n)).unwrap_or(&"");
        let labels = names.iter().map(|n| Some((*n).to_owned())).collect();
        return ((*shortest).to_owned(), labels);
    }
    let first = &words[0];
    let family = first[..lead]
        .iter()
        .chain(&first[first.len() - trail..])
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let labels = words
        .iter()
        .map(|w| {
            let label = w[lead..w.len() - trail].join(" ");
            let label = label.trim_matches(|c| matches!(c, '"' | '(' | ')')).trim();
            (!label.is_empty()).then(|| label.to_owned())
        })
        .collect();
    (family, labels)
}

/// Every item the catalog can list, by name. Without `blueprints` (a build
/// cooked before they were) items still list, with fewer facts.
pub fn catalog(cooked: &CookedData, blueprints: Option<&BlueprintIndex>) -> Vec<CatalogItem> {
    fold(Reader::new(cooked, blueprints).records())
}

fn fold(records: Vec<Record>) -> Vec<CatalogItem> {
    // Same type, size and name: one item.
    let mut entries: Vec<Vec<Record>> = Vec::new();
    let mut slot: HashMap<(String, String, i32, String), usize> = HashMap::new();
    for r in records {
        let key = (
            r.facts.item_type.to_owned(),
            r.facts.sub_type.to_owned(),
            r.facts.size,
            r.name.clone(),
        );
        let at = *slot.entry(key).or_insert_with(|| {
            entries.push(Vec::new());
            entries.len() - 1
        });
        entries[at].push(r);
    }

    // Colourways: one record stem, or one blueprint family. A twin may carry
    // either, so every record speaks for its entry.
    let mut owner: Vec<usize> = Vec::new();
    let mut signals: Vec<Signals> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        for r in entry {
            let fold = folds(r.facts.item_type);
            owner.push(i);
            signals.push(Signals {
                guard: format!("{}|{}", r.facts.item_type, r.facts.sub_type),
                model: r.blueprint.filter(|_| fold).map(|(_, f)| f.to_owned()),
                stem: r.stem.filter(|_| fold).map(str::to_owned),
            });
        }
    }
    // The twins of one entry belong together whatever their stems say: join
    // the groups they fall into.
    let mut group_of: Vec<Option<usize>> = vec![None; entries.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for members in group_families(&signals) {
        let mut mine: Vec<usize> = members.iter().map(|&m| owner[m]).collect();
        mine.dedup();
        let joined = mine.iter().find_map(|&e| group_of[e]);
        let at = joined.unwrap_or_else(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        for e in mine {
            match group_of[e] {
                None => {
                    group_of[e] = Some(at);
                    groups[at].push(e);
                }
                Some(other) if other != at => {
                    let moved = std::mem::take(&mut groups[other]);
                    for m in &moved {
                        group_of[*m] = Some(at);
                    }
                    groups[at].extend(moved);
                }
                Some(_) => {}
            }
        }
    }

    let mut out: Vec<CatalogItem> = Vec::with_capacity(entries.len());
    for mut group in groups.into_iter().filter(|g| !g.is_empty()) {
        group.sort_unstable();
        let names: Vec<&str> = group.iter().map(|&e| entries[e][0].name.as_str()).collect();
        let (family_name, labels) = name_family(&names);
        let family = entries[group[0]][0].guid.clone();
        for (&e, label) in group.iter().zip(labels) {
            let entry = &entries[e];
            let first = &entry[0];
            let (stat, note) = first.facts.column();
            out.push(CatalogItem {
                guids: entry.iter().map(|r| r.guid.clone()).collect(),
                name: first.name.clone(),
                item_type: first.facts.item_type.to_owned(),
                grade: first.facts.grade,
                maker: entry.iter().find_map(|r| r.facts.maker).map(str::to_owned),
                stat,
                note,
                family: family.clone(),
                family_name: family_name.clone(),
                label: label.filter(|_| group.len() > 1),
                blueprint: entry
                    .iter()
                    .find_map(|r| r.blueprint)
                    .map(|(b, f)| (b.to_owned(), f.to_owned())),
            });
        }
    }
    out.sort_by(|a, b| (a.name.to_lowercase(), &a.guids).cmp(&(b.name.to_lowercase(), &b.guids)));
    out
}

/// The opened item's facts; empty for an unknown record.
pub fn facts(
    cooked: &CookedData,
    blueprints: Option<&BlueprintIndex>,
    guid: &str,
) -> Vec<CatalogFact> {
    let item = guid
        .parse::<crate::Guid>()
        .ok()
        .and_then(|g| cooked.holotable.items.as_ref()?.get(&g));
    item.map(|i| Reader::new(cooked, blueprints).facts(guid, i).list())
        .unwrap_or_default()
}

/// What a mission without a readable title goes by.
pub const UNTITLED: &str = "Untitled contract";

pub fn mission_title(m: &crate::MissionEntry) -> &str {
    m.title
        .as_deref()
        .filter(|t| readable(t))
        .unwrap_or(UNTITLED)
}

/// Item GUID → the titles of the missions that hand it out, each once.
pub fn rewards(cooked: &CookedData) -> HashMap<&str, Vec<&str>> {
    let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
    for m in &cooked.missions {
        let title = mission_title(m);
        for r in &m.item_rewards {
            let titles = out.entry(r.entity_guid.as_str()).or_default();
            if !titles.contains(&title) {
                titles.push(title);
            }
        }
    }
    for titles in out.values_mut() {
        titles.sort_unstable();
    }
    out
}

/// Where any of `guids` drops, the best chance first. A place with several
/// container kinds counts the kind most likely to hold it.
pub fn loot_places(loot: &LootIndex, guids: &[String]) -> Vec<LootAt> {
    let mut best: HashMap<&str, (f32, u32)> = HashMap::new();
    for drop in guids.iter().flat_map(|g| loot.get(g)) {
        for &(place, containers) in &drop.places {
            let at = best.entry(loot.place(place).name.as_str()).or_default();
            if (drop.chance, containers) > *at {
                *at = (drop.chance, containers);
            }
        }
    }
    let mut out: Vec<LootAt> = best
        .into_iter()
        .map(|(place, (chance, containers))| LootAt {
            place: place.to_owned(),
            containers,
            chance,
        })
        .collect();
    out.sort_by(|a, b| {
        b.chance
            .total_cmp(&a.chance)
            .then(b.containers.cmp(&a.containers))
            .then_with(|| a.place.cmp(&b.place))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::{LootDrop, LootPlace};

    fn facts_of<'a>(item_type: &'a str, sub_type: &'a str, text: &'a str) -> Facts<'a> {
        let text = described(text);
        Facts {
            item_type,
            sub_type,
            size: 1,
            grade: 1,
            class: text.get("Class").copied(),
            maker: text.get("Manufacturer").copied(),
            text,
        }
    }

    fn record<'a>(
        guid: &str,
        name: &str,
        item_type: &'a str,
        stem: &'a str,
        blueprint: Option<(&'a str, &'a str)>,
    ) -> Record<'a> {
        Record {
            guid: guid.into(),
            name: name.into(),
            facts: facts_of(item_type, "Heavy", ""),
            stem: Some(stem),
            blueprint,
        }
    }

    #[test]
    fn a_gun_lists_only_the_mounts_it_has() {
        assert_eq!(
            mounts("Optics (S2), Barrel (N/A), Underbarrel (S3)").as_deref(),
            Some("Optics (S2), Underbarrel (S3)")
        );
        assert_eq!(mounts("Optics (N/A)"), None);
    }

    #[test]
    fn colourways_fold_and_twins_merge() {
        let out = fold(vec![
            record("1", "ADP Core", "Char_Armor_Torso", "adp_core_01", None),
            record(
                "2",
                "ADP Core Dark Green",
                "Char_Armor_Torso",
                "adp_core_01",
                None,
            ),
            // The same item a second time, under a stem of its own.
            record(
                "3",
                "ADP Core Dark Green",
                "Char_Armor_Torso",
                "adp_loot",
                None,
            ),
            // Another stem, joined by its blueprint family.
            record(
                "4",
                "ADP Core Red",
                "Char_Armor_Torso",
                "adp_x",
                Some(("b4", "f")),
            ),
            record(
                "5",
                "ADP Core",
                "Char_Armor_Torso",
                "adp_y",
                Some(("b5", "f")),
            ),
        ]);
        assert_eq!(out.len(), 3);
        assert!(
            out.iter()
                .all(|i| i.family == "1" && i.family_name == "ADP Core")
        );
        assert_eq!(out[0].label, None);
        assert_eq!(out[0].guids, ["1", "5"]);
        assert_eq!(out[0].blueprint, Some(("b5".into(), "f".into())));
        assert_eq!(out[1].label.as_deref(), Some("Dark Green"));
        assert_eq!(out[1].guids, ["2", "3"]);
        assert_eq!(out[2].label.as_deref(), Some("Red"));
    }

    #[test]
    fn ship_parts_and_other_types_stay_apart() {
        let out = fold(vec![
            record("1", "Atlas", "QuantumDrive", "qdrv", None),
            record("2", "Yeager", "QuantumDrive", "qdrv", None),
            record("3", "Antium Core Jet", "Char_Armor_Helmet", "antium", None),
            record("4", "Antium Core", "Char_Armor_Torso", "antium", None),
        ]);
        let mut families: Vec<&str> = out.iter().map(|i| i.family.as_str()).collect();
        families.sort_unstable();
        assert_eq!(families, ["1", "2", "3", "4"]);
        assert!(out.iter().all(|i| i.label.is_none()));
    }

    #[test]
    fn family_names_take_the_words_in_common() {
        let (name, labels) = name_family(&[
            "Lumin V SMG",
            "Lumin V \"Valor\" SMG",
            "Lumin V \"Dark Star\" SMG",
        ]);
        assert_eq!(name, "Lumin V SMG");
        assert_eq!(
            labels,
            [None, Some("Valor".into()), Some("Dark Star".into())]
        );
        let (name, labels) = name_family(&["Star Kitten Helmet", "Voss"]);
        assert_eq!(name, "Voss");
        assert_eq!(labels[0].as_deref(), Some("Star Kitten Helmet"));
    }

    #[test]
    fn stems_drop_the_colourway_numbers_only() {
        assert_eq!(
            stem("EntityClassDefinition.adp_core_01_02_12"),
            "adp_core_01"
        );
        assert_eq!(stem("adp_core_01"), "adp_core");
        assert_eq!(
            stem("behr_rifle_ballistic_01_store"),
            "behr_rifle_ballistic_01_store"
        );
    }

    #[test]
    fn descriptions_give_the_column_and_the_facts() {
        let core = facts_of(
            "Char_Armor_Torso",
            "Heavy",
            "Item Type: Heavy Armor\\nDamage Reduction: 40%\\nTemp. Rating: -70 / 100 °C\\n\\nBuilt to last: it does.",
        );
        assert_eq!(
            core.column(),
            (Some("Heavy".into()), Some("40% reduction".into()))
        );
        let labels: Vec<&str> = core.list().iter().map(|f| f.label).collect();
        assert_eq!(labels, ["Class", "Damage reduction", "Temperature"]);

        let shield = facts_of(
            "Shield",
            "UNDEFINED",
            "Item Type: Shield Generator\\nManufacturer: Seal Corporation\\nSize: 1\\nGrade: A\\nClass: Military",
        );
        assert_eq!(
            shield.column(),
            (Some("S1".into()), Some("Military".into()))
        );
        let list = shield.list();
        assert_eq!(list[1].value, "A");
        assert_eq!(list[3].value, "Seal Corporation");

        let smg = facts_of(
            "WeaponPersonal",
            "Small",
            "Item Type: SMG\\nClass: Energy (Laser)\\nMagazine Size: 40",
        );
        assert_eq!(smg.column(), (Some("SMG".into()), Some("Energy".into())));
    }

    #[test]
    fn unreadable_names_are_left_out() {
        assert!(readable("ADP Core"));
        assert!(readable("FR-66"));
        for name in [
            "",
            "@item_Name_x",
            "item_Name_alb_hat",
            "PH - eld_shirt",
            "<= PLACEHOLDER =>",
            "LOC_EMPTY",
        ] {
            assert!(!readable(name), "{name}");
        }
    }

    #[test]
    fn loot_takes_the_best_chance_per_place() {
        let place = |name: &str| LootPlace {
            guid: name.into(),
            name: name.into(),
        };
        let drop = |chance, places: &[(u32, u32)]| LootDrop {
            chance,
            expected: chance,
            places: places.to_vec(),
        };
        let loot = LootIndex {
            places: vec![place("Daymar"), place("Yela")],
            items: HashMap::from([
                ("a".to_string(), vec![drop(0.02, &[(0, 40), (1, 30)])]),
                ("b".to_string(), vec![drop(0.05, &[(1, 3)])]),
            ]),
        };
        let at = loot_places(&loot, &["a".into(), "b".into(), "c".into()]);
        assert_eq!(at.len(), 2);
        assert_eq!((at[0].place.as_str(), at[0].containers), ("Yela", 3));
        assert_eq!((at[1].place.as_str(), at[1].containers), ("Daymar", 40));
    }

    /// How the real build folds, per type.
    #[test]
    #[ignore = "needs a cooked build: set STARLUME_REAL_BUILD_DIR"]
    fn real_build() {
        let dir = std::path::PathBuf::from(
            std::env::var("STARLUME_REAL_BUILD_DIR").expect("set STARLUME_REAL_BUILD_DIR"),
        );
        let version = crate::cooked::DATA_COOK_VERSION;
        let load = |file: &str| dir.join(file);
        let cooked = sc_holotable::asset::ProcessedSnapshot::<CookedData>::load(
            &load("foundations.cook"),
            version,
        )
        .expect("foundations.cook")
        .into_index();
        let blueprints = sc_holotable::asset::ProcessedSnapshot::<BlueprintIndex>::load(
            &load("blueprints.cook"),
            version,
        )
        .expect("blueprints.cook")
        .into_index();
        let start = std::time::Instant::now();
        let items = catalog(&cooked, Some(&blueprints));
        eprintln!("{} items in {:?}", items.len(), start.elapsed());
        let mut by_type: BTreeMap<&str, (usize, std::collections::BTreeSet<&str>, usize)> =
            BTreeMap::new();
        for i in &items {
            let e = by_type.entry(&i.item_type).or_default();
            e.0 += 1;
            e.1.insert(&i.family);
            e.2 += usize::from(i.stat.is_some());
        }
        for (t, (n, families, stats)) in &by_type {
            eprintln!(
                "{n:>5} items {:>5} families {stats:>5} with a stat  {t}",
                families.len()
            );
        }
        let mut sizes: HashMap<&str, usize> = HashMap::new();
        for i in &items {
            *sizes.entry(&i.family).or_default() += 1;
        }
        let mut large: Vec<_> = sizes.into_iter().collect();
        large.sort_by_key(|(f, n)| (std::cmp::Reverse(*n), *f));
        for (family, n) in large.into_iter().take(12) {
            let one: Vec<&CatalogItem> = items.iter().filter(|i| i.family == family).collect();
            let labels: Vec<_> = one.iter().take(5).map(|i| i.label.as_deref()).collect();
            eprintln!(
                "{n:>4}  {} {} {labels:?}",
                one[0].item_type, one[0].family_name
            );
        }
        assert!(items.len() > 4_000);
    }
}
