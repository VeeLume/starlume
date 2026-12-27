//! Where items drop: per item, the container fills that can yield it and
//! the places those containers sit. Reference framework (CONTRIBUTING
//! module rule 4), for Plans' Looting and the Items page.
//!
//! Built in the cook from sc-holotable's simulated drops
//! ([`sc_holotable::loot::Drops`]) and written beside it; loaded only when
//! something asks, so it costs nothing while Plans is closed. Only drops in
//! a container placed on the star map are kept (NPC loot and mission
//! content have no place to send you), and place names are resolved here so
//! the file is self-contained: a container carries what drawing it takes.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use sc_holotable::Foundations;
use sc_holotable::asset::{
    AssetIndexBuilder, AssetSource, CharacterDefinition, Datacore, Guid, LocaleMap, Material,
    MeshGeometry, RecordCollection,
};
use sc_holotable::locations::LocationKind;
use sc_holotable::loot::{
    DropSource, Drops, HolderKind, Holders, LootPlacements, LootTables, Lootables,
};
use sc_holotable::visuals::{Body, InventoryView, Scene, Visual};
use serde::{Deserialize, Serialize};

use crate::names::real;
use crate::ships::ShipVisuals;

/// Simulated fills per lootable config: a chance below about `1 / RUNS`
/// may be missed.
const RUNS: u32 = 2_000;

/// The loot of one build.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LootIndex {
    /// Every place a kept drop names; drops point into it.
    pub places: Vec<LootPlace>,
    /// Every container a kept drop comes out of; drops point into it.
    pub containers: Vec<LootContainer>,
    /// How the inventory lights and turns what it shows: the containers'
    /// pictures are lit the same way.
    pub view: InventoryView,
    /// By item record GUID, most likely first.
    pub items: HashMap<String, Vec<LootDrop>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootPlace {
    /// The `StarMapObject` GUID.
    pub guid: String,
    pub name: String,
}

/// A kind of container, as a player tells them apart: records that look
/// the same are one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootContainer {
    /// One entity record that looks like this.
    pub guid: Guid,
    /// A corpse or a person, not a box: no name and no picture.
    pub body: bool,
    /// What drawing it takes; `None` for a body, and for one without a
    /// model.
    pub look: Option<ContainerLook>,
}

/// The containers of one kind at one place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LootAt {
    /// The [`LootIndex::places`] index.
    pub place: u32,
    /// Where one can be.
    pub spots: u32,
    /// How many stand there at a time, by the spawn weights: fewer than the
    /// spots where they share them with other things. How the game rolls
    /// the weights was not read, so this is an estimate.
    pub boxes: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContainerLook {
    pub scene: Scene,
    pub visual: Visual,
}

/// The places where one kind of container yields the item with one chance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootDrop {
    /// The container ([`LootIndex::containers`] index), when it is known.
    pub container: Option<u32>,
    /// The chance one fill yields at least one.
    pub chance: f32,
    /// The places ([`LootIndex::places`] index) with how many such
    /// containers each has, most first. An item names a place once per kind
    /// of container, under its best chance there.
    pub places: Vec<LootAt>,
}

impl LootIndex {
    pub fn get(&self, item: &str) -> &[LootDrop] {
        self.items.get(item).map_or(&[], Vec::as_slice)
    }

    pub fn place(&self, index: u32) -> &LootPlace {
        &self.places[index as usize]
    }
}

/// Simulate the loot tables and keep what Plans can send you to. Empty
/// without the p4k: the containers' placements are read from it.
pub(crate) fn build_loot(
    datacore: &Datacore,
    foundations: &Foundations,
    locale: &LocaleMap,
    assets: Option<&AssetSource>,
    visuals: &ShipVisuals,
) -> LootIndex {
    let Some(assets) = assets else {
        return LootIndex::default();
    };
    let tables = LootTables::build(datacore, &foundations.items, &foundations.tags);
    let lootables = Lootables::build(datacore, &tables);
    let placements = match LootPlacements::cook(assets, &lootables) {
        Ok(p) => p,
        Err(e) => {
            tracing::warn!("loot placements unreadable ({e}); no loot index");
            return LootIndex::default();
        }
    };
    let drops = Drops::build(&tables, &lootables, &placements, &foundations.items, RUNS);
    let name_of = |g: &Guid| {
        let location = foundations.locations.get(g)?;
        let name = location.display_name(locale)?;
        if name.trim().is_empty() || name.starts_with('@') {
            return None;
        }
        // An outpost the game never named still stands on its moon.
        real(name)
            .or_else(|| {
                matches!(
                    location.kind,
                    LocationKind::Outpost
                        | LocationKind::OutpostInvalidQt
                        | LocationKind::OutpostOnInteraction
                )
                .then_some("Unnamed outpost")
            })
            .map(str::to_owned)
    };
    let mut kinds = Containers::default();
    let holders = Holders::build(datacore, &foundations.items, &foundations.tags, &lootables);
    let share_of = |source: &DropSource| source.spawn_chance as f32;
    // The paint its spawn slot asks for (`Medical`, `Armour_Legendary`): one
    // record is a medical, an armour or a weapon box by this alone.
    let paint_of = |source: &DropSource| {
        let config = lootables
            .get(&source.lootable)?
            .configs
            .get(source.config)?;
        let tags = config.geometry_tags.iter();
        let names: Vec<&str> = tags
            .filter_map(|t| Some(foundations.tags.get(t)?.name.as_str()))
            .collect();
        Some(names.join(" "))
    };
    let mut out = index(&drops, name_of, share_of, |source| {
        let guid = source.container.as_ref()?;
        let body = holders
            .get(guid)
            .is_some_and(|h| matches!(h.kind, HolderKind::Corpse | HolderKind::Npc));
        let paint = paint_of(source).unwrap_or_default();
        Some(kinds.of(guid, &paint, body, || look(guid, &paint, visuals, assets)))
    });
    out.containers = kinds.found;
    out.view = InventoryView::build(datacore);
    out
}

/// A container's recipe, drawn as the game places it, in its slot's paint.
fn look(
    guid: &Guid,
    paint: &str,
    visuals: &ShipVisuals,
    assets: &AssetSource,
) -> Option<ContainerLook> {
    let visual = visuals.visuals.get(guid)?;
    let mut scene =
        visuals
            .visuals
            .scene(&visuals.palettes, guid, None, Body::default(), |path| {
                CharacterDefinition::read(assets, path).map_err(|e| e.to_string())
            })?;
    // The scene is the record's own. A box is one model, so its paint is
    // that model's variant and the palette that comes with it.
    if !paint.is_empty()
        && let Some(painted) = visual.look(&[paint])
        && let [piece] = scene.root.pieces.as_mut_slice()
    {
        piece.geometry = painted.geometry;
        piece.material = painted.material;
        let palette = painted.palette.as_ref();
        scene.root.palette = palette.and_then(|p| visuals.palettes.resolve(p)).cloned();
        scene.root.palette_from = scene.root.palette.is_none().then(|| piece.clone());
    }
    // A record that names no palette is drawn in its material's.
    scene.fill_palettes(&visuals.palettes, |piece| match &piece.material {
        Some(path) => Material::read(assets, &mtl(path)).ok(),
        None => Material::of_geometry(assets, &piece.geometry).ok()?,
    });
    Some(ContainerLook {
        scene,
        visual: visual.clone(),
    })
}

/// An authored material path with its extension.
fn mtl(path: &str) -> String {
    match path.to_ascii_lowercase().ends_with(".mtl") {
        true => path.to_owned(),
        false => format!("{path}.mtl"),
    }
}

/// The kinds of container met so far.
#[derive(Default)]
struct Containers {
    found: Vec<LootContainer>,
    /// By record and paint.
    met: HashMap<(Guid, String), u32>,
}

impl Containers {
    /// The kind `guid` in `paint` is, a new one unless something looks just
    /// like it.
    fn of(
        &mut self,
        guid: &Guid,
        paint: &str,
        body: bool,
        look: impl FnOnce() -> Option<ContainerLook>,
    ) -> u32 {
        let key = (*guid, paint.to_owned());
        if let Some(&at) = self.met.get(&key) {
            return at;
        }
        // What a killed Vanduul leaves is an entity without a model.
        let look = look().filter(|l| !l.scene.root.pieces.is_empty());
        let body = body || look.is_none();
        let look = look.filter(|_| !body);
        let same = self.found.iter().position(|c| match (&c.look, &look) {
            _ if body => c.body,
            (Some(a), Some(b)) => alike(&a.scene, &b.scene),
            _ => false,
        });
        let at = same.unwrap_or_else(|| {
            self.found.push(LootContainer {
                guid: *guid,
                body,
                look,
            });
            self.found.len() - 1
        }) as u32;
        self.met.insert(key, at);
        at
    }
}

/// Whether two containers draw the same, whichever records they are.
fn alike(a: &Scene, b: &Scene) -> bool {
    a.root.pieces == b.root.pieces
        && a.root.palette == b.root.palette
        && a.root.attachments == b.root.attachments
}

/// One container fill: its chance, its container and where that sits.
type Fill = (f32, Option<u32>, Vec<LootAt>);

/// One item's fills as drops, the most likely first: each place once per
/// kind of container, under its best chance. Loot counts per outpost and
/// per faction, so an item has dozens of fills and most repeat a place at
/// worse odds.
fn best_per_place(fills: Vec<Fill>) -> Vec<LootDrop> {
    /// The chances of one kind of container at one place.
    type Found = Vec<(f32, LootAt)>;
    let mut at: BTreeMap<(Option<u32>, u32), Found> = BTreeMap::new();
    for (chance, container, places) in fills {
        for place in places {
            at.entry((container, place.place))
                .or_default()
                .push((chance, place));
        }
    }
    let mut drops: BTreeMap<(Reverse<u32>, Option<u32>), LootDrop> = BTreeMap::new();
    for ((container, place), found) in at {
        let chance = found.iter().map(|f| f.0).fold(0.0, f32::max);
        // The chances are simulated, so two fills of one table differ a
        // little. Those near the best one count with it.
        let near = || found.iter().filter(|f| f.0 * 2.0 >= chance).map(|f| f.1);
        let all = LootAt {
            place,
            spots: near().map(|a| a.spots).sum(),
            boxes: near().map(|a| a.boxes).sum(),
        };
        // The bits of positive floats order as the floats do.
        drops
            .entry((Reverse(chance.to_bits()), container))
            .or_insert_with(|| LootDrop {
                container,
                chance,
                places: Vec::new(),
            })
            .places
            .push(all);
    }
    let mut out: Vec<LootDrop> = drops.into_values().collect();
    for drop in &mut out {
        drop.places.sort_by_key(|a| Reverse(a.spots));
    }
    out
}

/// List every file drawing `loot`'s containers reads, so a picture never
/// opens the whole archive: their materials, those of the layers in them,
/// all their textures, and the logos of their palettes. The models are
/// listed with the ships'.
pub(crate) fn add_files(loot: &LootIndex, assets: &AssetSource, index: &mut AssetIndexBuilder) {
    index.add(HUE_LUT);
    // The renderer asks for the material of a layer that names none, too.
    index.add_material("");
    let mut open: Vec<String> = Vec::new();
    for look in loot.containers.iter().filter_map(|c| c.look.as_ref()) {
        if let Some(palette) = &look.scene.root.palette
            && !palette.decal_texture.is_empty()
        {
            texture_files(&palette.decal_texture).for_each(|f| index.add(&f));
        }
        for piece in &look.scene.root.pieces {
            open.extend(piece.material.clone().or_else(|| {
                MeshGeometry::read(assets, &piece.geometry)
                    .ok()?
                    .material_path(&piece.geometry)
            }));
        }
    }
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(path) = open.pop() {
        if path.is_empty() || !seen.insert(path.to_ascii_lowercase()) {
            continue;
        }
        index.add_material(&path);
        let Ok(material) = Material::read(assets, &mtl(&path)) else {
            continue;
        };
        for sub in material.submaterials {
            open.extend(sub.layers.into_iter().map(|l| l.path));
            for texture in sub.textures {
                if seen.insert(texture.file.to_ascii_lowercase()) {
                    texture_files(&texture.file).for_each(|f| index.add(&f));
                }
            }
        }
    }
}

/// The lookup table of the layer shader's hue shift.
const HUE_LUT: &str = r"Engine\EngineAssets\Textures\layerblendHueLUT.dds";

/// The archive files a texture can be split into: the base, its larger
/// levels, and the same for its alpha.
fn texture_files(path: &str) -> impl Iterator<Item = String> + use<> {
    let path = path.replace('\\', "/");
    let stem = match path.rsplit_once('.') {
        Some((stem, ext)) if !ext.contains('/') => stem.to_owned(),
        _ => path,
    };
    let part = move |end: String| format!("{stem}.dds{end}");
    ["".to_owned(), ".a".to_owned()]
        .into_iter()
        .chain((1..=8).flat_map(|n| [format!(".{n}"), format!(".{n}a")]))
        .map(part)
}

/// Fold `drops` into the index, naming places with `name_of` (an unnamed
/// place is dropped; a drop left with none is too) and sorting containers
/// with `kind_of`. `share_of` is the part of a source's spots that has its
/// container at a time.
fn index(
    drops: &Drops,
    name_of: impl Fn(&Guid) -> Option<String>,
    share_of: impl Fn(&DropSource) -> f32,
    mut kind_of: impl FnMut(&DropSource) -> Option<u32>,
) -> LootIndex {
    let mut out = LootIndex::default();
    let mut slot: HashMap<Guid, Option<u32>> = HashMap::new();
    for (item, list) in drops.iter() {
        let mut fills = Vec::new();
        for drop in list {
            let source = drops.source(drop);
            let share = share_of(source);
            let places: Vec<LootAt> = source
                .places
                .iter()
                .filter_map(|(place, n)| {
                    let at = *slot.entry(*place).or_insert_with(|| {
                        let name = name_of(place)?;
                        out.places.push(LootPlace {
                            guid: place.to_string(),
                            name,
                        });
                        Some(out.places.len() as u32 - 1)
                    });
                    Some(LootAt {
                        place: at?,
                        spots: *n as u32,
                        boxes: *n as f32 * share,
                    })
                })
                .collect();
            if places.is_empty() {
                continue;
            }
            let container = kind_of(source);
            fills.push((drop.chance as f32, container, places));
        }
        let kept = best_per_place(fills);
        if !kept.is_empty() {
            out.items.insert(item.to_string(), kept);
        }
    }
    tracing::info!(
        items = out.items.len(),
        places = out.places.len(),
        "loot index built"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spots where one in four has its container.
    fn at(place: u32, spots: u32) -> LootAt {
        LootAt {
            place,
            spots,
            boxes: spots as f32 / 4.0,
        }
    }

    #[test]
    fn a_texture_is_all_its_parts() {
        let files: Vec<String> = texture_files("objects\\box\\lid_ddna.tif").collect();
        assert_eq!(files.len(), 18);
        for file in ["", ".a", ".8", ".1a"] {
            assert!(files.contains(&format!("objects/box/lid_ddna.dds{file}")));
        }
    }

    #[test]
    fn a_place_counts_once_at_its_best_chance() {
        let drops = best_per_place(vec![
            (0.02, None, vec![at(0, 50), at(2, 1)]),
            (0.10, None, vec![at(0, 5), at(1, 2)]),
            (0.10, None, vec![at(1, 9)]),
            (0.01, None, vec![at(1, 7)]),
        ]);
        assert_eq!(
            drops,
            [
                LootDrop {
                    container: None,
                    chance: 0.10,
                    places: vec![at(1, 11), at(0, 5)],
                },
                LootDrop {
                    container: None,
                    chance: 0.02,
                    places: vec![at(2, 1)],
                },
            ]
        );
    }

    #[test]
    fn each_kind_of_container_counts_for_itself() {
        let drops = best_per_place(vec![
            (0.73, Some(0), vec![at(0, 22)]),
            // The same table simulated in another room.
            (0.70, Some(0), vec![at(0, 14)]),
            (0.02, Some(1), vec![at(0, 200)]),
            (0.02, Some(0), vec![at(0, 9)]),
        ]);
        let read: Vec<_> = drops
            .iter()
            .map(|d| (d.container, d.chance, d.places.clone()))
            .collect();
        assert_eq!(
            read,
            [
                (Some(0), 0.73, vec![at(0, 36)]),
                (Some(1), 0.02, vec![at(0, 200)]),
            ]
        );
    }
}
