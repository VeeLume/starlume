//! What the containers loot comes in are called. The game has no names for
//! them ("Standard Container" for most), so these are Starlume's own, by the
//! model's file name. Read on demand, not cooked: a better name needs no new
//! cook.

use crate::loot::LootContainer;

/// By how the model's file name starts, lower case; the first match counts.
const NAMES: &[(&str, &str)] = &[
    ("crate_weapon_1_", "Long weapon crate"),
    ("crate_weapon_3_01", "Flat weapon case"),
    ("crate_weapon_3_075", "Weapon case"),
    ("crate_metal_loot_1_small", "Small metal crate"),
    ("crate_metal_2_", "Metal crate"),
    ("crate_armor_1_", "Armour crate"),
    ("crate_loot_dct_", "Derelict crate"),
    ("box_plastic_9_a", "Small plastic box"),
    ("box_plastic_9_b", "Medium plastic box"),
    ("box_plastic_9_c", "Large plastic box"),
    ("loot_storage_generic_small", "Small storage box"),
    ("loot_storage_generic_medium", "Medium storage box"),
    ("loot_storage_generic_large", "Large storage box"),
    ("medical_cabinet_", "Medical cabinet"),
    ("cargo_multipurpose_1_0125", "Cargo box, 1 SCU"),
];

/// `LOOT_storage_<what>_<rarity>_1_<size>`: what the box is made for.
const STORAGE: &[(&str, &str)] = &[
    ("armour", "armour box"),
    ("weapon", "weapon box"),
    ("food", "food box"),
    ("tool", "tool box"),
];

impl LootContainer {
    /// What it is called; `None` for a body and for a model not met yet.
    pub fn name(&self) -> Option<String> {
        let scene = &self.look.as_ref()?.scene;
        name_of(&scene.root.pieces.first()?.geometry)
    }
}

fn name_of(model: &str) -> Option<String> {
    let stem = model.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    if let Some((_, name)) = NAMES.iter().find(|(start, _)| stem.starts_with(start)) {
        return Some((*name).to_owned());
    }
    let mut words = stem.strip_prefix("loot_storage_")?.split('_');
    let what = words.next()?;
    let (_, what) = STORAGE.iter().find(|(w, _)| *w == what)?;
    let size = words.find_map(|w| match w {
        "small" => Some("Small"),
        "medium" => Some("Medium"),
        "large" => Some("Large"),
        _ => None,
    })?;
    Some(format!("{size} {what}"))
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn a_model_says_what_it_is() {
        // Both slashes occur in the game's paths.
        for (model, name) in [
            (
                "Objects\\prop\\storage\\crate\\crate_weapon_1_01x005x00375_a.cga",
                Some("Long weapon crate"),
            ),
            (
                "Objects/prop/storage/crate/crate_weapon_3_075x045x00375_c.cga",
                Some("Weapon case"),
            ),
            (
                "Objects/prop/storage/crate/crate_metal_loot_1_small_b.cga",
                Some("Small metal crate"),
            ),
            (
                "Objects/prop/loot/storage/armour/LOOT_storage_armour_rare_1_large_a.cga",
                Some("Large armour box"),
            ),
            ("Objects/prop/barrel_1_a.cga", None),
        ] {
            assert_eq!(name_of(model).as_deref(), name, "{model}");
        }
    }
}
