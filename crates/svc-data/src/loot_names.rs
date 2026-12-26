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

/// The models used for everything, whose paint has a logo that says what
/// one is for, with the word of their name it takes the place of.
const SHELLS: &[(&str, &str)] = &[
    ("box_plastic_9_", "plastic"),
    ("crate_metal_loot_1_", "metal"),
    // The other cases of this kind have an ammunition symbol of their own
    // and do not show the logo, though their paint names one.
    ("crate_weapon_3_075x045x00375_b", "weapon"),
];

/// By the logo's folder, `brand/loot/<what>/`.
const LOGOS: &[(&str, &str)] = &[
    ("armour", "armour"),
    ("weapons", "weapon"),
    ("food", "food"),
    ("medical", "medical"),
    ("utility", "tool"),
];

impl LootContainer {
    /// What it is called; `None` for a body and for a model not met yet.
    pub fn name(&self) -> Option<String> {
        let part = &self.look.as_ref()?.scene.root;
        let model = &part.pieces.first()?.geometry;
        let logo = part.palette.as_ref().map_or("", |p| &p.decal_texture);
        Some(by_logo(name_of(model)?, model, logo))
    }
}

/// `name` by the logo on it: a plastic box with a cross is a medical box.
fn by_logo(name: String, model: &str, logo: &str) -> String {
    let stem = stem(model);
    let logo = logo.replace('\\', "/").to_ascii_lowercase();
    let shell = SHELLS.iter().find(|(start, _)| stem.starts_with(start));
    let what = logo
        .split_once("/brand/loot/")
        .and_then(|(_, rest)| rest.split('/').next())
        .and_then(|folder| LOGOS.iter().find(|(f, _)| *f == folder));
    let (Some((_, word)), Some((_, what))) = (shell, what) else {
        return name;
    };
    // The word can start the name: "Weapon case" with tools is a "Tool case".
    let name = name.to_ascii_lowercase().replace(word, what);
    name[..1].to_ascii_uppercase() + &name[1..]
}

/// A model's file name, lower case. Both slashes occur in the game's paths.
fn stem(model: &str) -> String {
    let file = model.rsplit(['/', '\\']).next().unwrap_or_default();
    file.to_ascii_lowercase()
}

fn name_of(model: &str) -> Option<String> {
    let stem = stem(model);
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
    use super::{by_logo, name_of};

    #[test]
    fn a_plain_box_is_what_its_logo_says() {
        let logo = |what: &str| {
            format!("objects/buildingsets/human/brand/loot/{what}/textures/logo/atlas.tif")
        };
        for (model, logo, name) in [
            ("box_plastic_9_a.cga", logo("medical"), "Small medical box"),
            ("box_plastic_9_c.cga", logo("armour"), "Large armour box"),
            ("box_plastic_9_b.cga", String::new(), "Medium plastic box"),
            (
                "crate_metal_loot_1_small_b.cga",
                logo("medical"),
                "Small medical crate",
            ),
            (
                "crate_weapon_3_075x045x00375_b.cga",
                logo("utility").replace('/', "\\"),
                "Tool case",
            ),
            (
                "crate_weapon_3_075x045x00375_b.cga",
                logo("weapons"),
                "Weapon case",
            ),
            // The logo is in the paint but not on the case.
            (
                "crate_weapon_3_075x045x00375_c.cga",
                logo("medical"),
                "Weapon case",
            ),
            (
                "crate_weapon_3_01x005x0025_a.cga",
                logo("medical"),
                "Flat weapon case",
            ),
            // Made for one thing, whatever paint it has.
            (
                "crate_weapon_1_01x005x00375_a.cga",
                logo("armour"),
                "Long weapon crate",
            ),
        ] {
            let plain = name_of(model).expect("a model with a name");
            assert_eq!(by_logo(plain, model, &logo), name);
        }
    }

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
