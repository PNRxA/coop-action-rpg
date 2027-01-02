//! Cosmetics: the dye catalogue and appearance-only look unlocks sold by the merchant.
//!
//! Dyes are account-wide unlocks (every character of the player can use them). The first twelve
//! are the original free palette (`paperdoll::DYES`, kept in the same order so old saves cycle
//! the same way); the rest are bought, crafted at the forge, or earned from compendium
//! milestones. Gear look unlocks (`(Slot, variant)`) let the wardrobe show a part without ever
//! owning the item.

use coop_protocol::{Rgba8, Slot};

use super::character::GEAR_LOOK_SLOTS;
use super::items::{def_for_part, magic_gear_looks, part_variants, ranged_gear_looks};

/// How a dye is obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DyeSource {
    Free,
    /// Sold in the merchant's cosmetics tab.
    Shop(u32),
    /// Made at the forge or the still (see `data/recipes.json`).
    Craft,
    /// Granted by a compendium milestone.
    Reward,
    /// A quest reward (`data/quests.json`, dialogue `dye` effects).
    Quest,
    /// The challenges' glint shelf: price in glints.
    Challenge(u32),
    /// A deed's step (`logic/deeds`).
    Deed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dye {
    pub id: &'static str,
    pub name: &'static str,
    pub rgb: Rgba8,
    pub source: DyeSource,
}

const fn mk_dye(
    id: &'static str,
    name: &'static str,
    r: u8,
    g: u8,
    b: u8,
    source: DyeSource,
) -> Dye {
    Dye {
        id,
        name,
        rgb: Rgba8::rgb(r, g, b),
        source,
    }
}

use DyeSource::{Challenge, Craft, Deed, Free, Quest, Reward, Shop};

/// Every dye. Append only: ids are saved, and outfit codes carry the place in this list.
pub const DYE_CATALOG: &[Dye] = &[
    // The original free palette (same colours as `paperdoll::DYES`).
    mk_dye("chalk", "Chalk", 240, 240, 235, Free),
    mk_dye("soot", "Soot", 40, 40, 48, Free),
    mk_dye("loam", "Loam", 70, 45, 30, Free),
    mk_dye("tanbark", "Tanbark", 150, 90, 40, Free),
    mk_dye("straw", "Straw", 230, 200, 110, Free),
    mk_dye("brick", "Brick", 200, 60, 50, Free),
    mk_dye("marigold", "Marigold", 230, 130, 50, Free),
    mk_dye("fern", "Fern", 90, 170, 80, Free),
    mk_dye("cornflower", "Cornflower", 60, 110, 170, Free),
    mk_dye("heather", "Heather", 110, 80, 170, Free),
    mk_dye("blossom", "Blossom", 220, 120, 170, Free),
    mk_dye("pewter", "Pewter", 200, 200, 210, Free),
    // Merchant dyes.
    mk_dye("crimson", "Crimson", 170, 24, 40, Shop(60)),
    mk_dye("coral", "Coral", 245, 120, 100, Shop(60)),
    mk_dye("rust", "Rust", 160, 70, 40, Shop(60)),
    mk_dye("apricot", "Apricot", 250, 180, 120, Shop(60)),
    mk_dye("buttercup", "Buttercup", 250, 220, 60, Shop(60)),
    mk_dye("olive", "Olive", 120, 120, 50, Shop(60)),
    mk_dye("lime", "Lime", 160, 220, 60, Shop(80)),
    mk_dye("pine", "Pine", 30, 90, 60, Shop(80)),
    mk_dye("mint", "Mint", 150, 230, 190, Shop(80)),
    mk_dye("teal", "Teal", 30, 130, 140, Shop(80)),
    mk_dye("sky", "Sky", 130, 190, 240, Shop(80)),
    mk_dye("navy", "Navy", 30, 40, 100, Shop(80)),
    mk_dye("indigo", "Indigo", 70, 50, 140, Shop(100)),
    mk_dye("lavender", "Lavender", 180, 160, 230, Shop(100)),
    mk_dye("plum", "Plum", 110, 40, 90, Shop(100)),
    mk_dye("rose", "Rose", 240, 90, 130, Shop(100)),
    mk_dye("cocoa", "Cocoa", 100, 60, 50, Shop(100)),
    mk_dye("sand", "Sand", 220, 200, 160, Shop(100)),
    mk_dye("slate", "Slate", 90, 100, 120, Shop(120)),
    mk_dye("charcoal", "Charcoal", 60, 60, 64, Shop(120)),
    mk_dye("snow", "Snow", 255, 255, 255, Shop(150)),
    mk_dye("ink", "Ink", 18, 18, 26, Shop(150)),
    mk_dye("seafoam", "Seafoam", 110, 200, 170, Shop(150)),
    mk_dye("peach", "Peach", 255, 200, 170, Shop(150)),
    mk_dye("wine", "Wine", 100, 20, 40, Shop(200)),
    mk_dye("moss", "Deep Moss", 60, 90, 40, Shop(200)),
    mk_dye("glacier", "Glacier", 200, 235, 250, Shop(250)),
    mk_dye("magenta", "Magenta", 210, 40, 160, Shop(250)),
    // Forge-made dyes (gems + moss).
    mk_dye("ember_red", "Ember Red", 255, 80, 40, Craft),
    mk_dye("tide_blue", "Tide Blue", 40, 150, 255, Craft),
    mk_dye("verdant", "Verdant", 40, 220, 110, Craft),
    mk_dye("dusk_violet", "Dusk Violet", 150, 70, 230, Craft),
    mk_dye("amber_glow", "Amber Glow", 255, 190, 60, Craft),
    mk_dye("shell_bone", "Shell Bone", 235, 220, 190, Craft),
    // Still-brewed dyes (professions).
    mk_dye("sporebloom", "Sporebloom", 70, 190, 150, Craft),
    mk_dye("deepwater", "Deepwater", 20, 70, 120, Craft),
    mk_dye("quartzlight", "Quartzlight", 225, 245, 255, Craft),
    mk_dye("slagglow", "Slagglow", 255, 120, 20, Craft),
    // Compendium rewards.
    mk_dye("lantern_gold", "Lantern Gold", 255, 214, 90, Reward),
    mk_dye("gloam", "Gloam", 70, 40, 110, Reward),
    mk_dye("prism", "Prism", 160, 255, 240, Reward),
    mk_dye("rootheart", "Rootheart", 140, 50, 30, Reward),
    mk_dye("starsteel", "Starsteel", 170, 200, 230, Reward),
    mk_dye("void", "Void", 10, 8, 20, Reward),
    // Quest rewards.
    mk_dye("inkwash", "Inkwash", 44, 58, 92, Quest),
    mk_dye("beacon_orange", "Beacon Orange", 255, 140, 40, Quest),
    mk_dye("wanderer_teal", "Wanderer's Teal", 40, 170, 160, Quest),
    mk_dye("kiln_glow", "Kiln Glow", 255, 110, 70, Quest),
    // The Galewell (act 4): a still-brewed dye and the act's quest dye.
    mk_dye("galeglass", "Galeglass", 170, 230, 235, Craft),
    mk_dye("sough_breath", "Sough Breath", 110, 215, 200, Quest),
    // The Slackwater (act 5): the act's quest dye and a still-brewed one.
    mk_dye("drowned_light", "Drowned Light", 230, 255, 128, Quest),
    mk_dye("coral_rust", "Coral Rust", 208, 110, 88, Craft),
    // The Plumbless (act 6): the act's quest dye.
    mk_dye("first_dusk", "First Dusk", 186, 132, 206, Quest),
    // The challenges' glint shelf.
    mk_dye("tallowlight", "Tallowlight", 255, 234, 158, Challenge(60)),
    mk_dye("wickblue", "Wickblue", 96, 132, 236, Challenge(60)),
    mk_dye(
        "lampblack_rose",
        "Lampblack Rose",
        138,
        72,
        90,
        Challenge(80),
    ),
    // What the first of a rare foe leaves (one a biome), and every mini-boss beaten.
    mk_dye("cutpurse_gold", "Cutpurse Gold", 214, 176, 46, Reward),
    mk_dye("hare_glass", "Hare Glass", 196, 236, 244, Reward),
    mk_dye("stoat_ember", "Stoat Ember", 236, 92, 44, Reward),
    mk_dye("hopper_rose", "Hopper Rose", 240, 150, 176, Reward),
    mk_dye("shrimp_brass", "Shrimp Brass", 196, 150, 74, Reward),
    mk_dye("stray_pewter", "Stray Pewter", 150, 154, 166, Reward),
    mk_dye("old_bell", "Old Bell", 126, 112, 58, Reward),
    // Deeds: every place of a country, a full larder, a moonless night.
    mk_dye("cistern_green", "Cistern Green", 46, 116, 98, Deed),
    mk_dye("facet_violet", "Facet Violet", 126, 104, 222, Deed),
    mk_dye("soot_plum", "Soot Plum", 74, 48, 72, Deed),
    mk_dye("pennant_rose", "Pennant Rose", 214, 98, 112, Deed),
    mk_dye("salt_crust", "Salt Crust", 206, 222, 208, Deed),
    mk_dye("lilac_slate", "Lilac Slate", 134, 126, 172, Deed),
    mk_dye("paprika", "Paprika", 212, 84, 30, Deed),
    mk_dye("moonless_blue", "Moonless Blue", 20, 30, 66, Deed),
    // (From here on: what 0.5.2 didn't have.)
    // A region of the bestiary, every foe of it beaten.
    mk_dye("heart_of_geode", "Heart of Geode", 232, 126, 206, Reward),
    mk_dye("ray_wing", "Ray-Wing", 88, 84, 132, Reward),
    mk_dye("splicers_red", "Splicer's Red", 158, 26, 48, Reward),
    // The Eaves (act 7): the act's quest dye, and a deed's.
    mk_dye("first_morning", "First Morning", 255, 206, 150, Quest),
    mk_dye("ticking_blue", "Ticking Blue", 112, 122, 206, Deed),
    // Its rare foe's.
    mk_dye(
        "silverfish_sheen",
        "Silverfish Sheen",
        186,
        190,
        214,
        Reward,
    ),
    // The Dead Mile (docs/LAMP_CART.md).
    mk_dye("lamp_oil", "Lamp Oil", 204, 142, 40, Reward),
];

pub fn dye(id: &str) -> Option<&'static Dye> {
    DYE_CATALOG.iter().find(|d| d.id == id)
}

/// Dye ids that need no unlock.
pub fn free_dyes() -> impl Iterator<Item = &'static Dye> {
    DYE_CATALOG.iter().filter(|d| d.source == Free)
}

/// Colours the wardrobe cycles through: free dyes first, then unlocked ones in catalogue order.
pub fn usable_dye_colours(unlocked: &std::collections::BTreeSet<String>) -> Vec<Rgba8> {
    DYE_CATALOG
        .iter()
        .filter(|d| d.source == Free || unlocked.contains(d.id))
        .map(|d| d.rgb)
        .collect()
}

/// Name of the dye with this colour, if it's a catalogue dye.
pub fn dye_name(c: Rgba8) -> Option<&'static str> {
    DYE_CATALOG.iter().find(|d| d.rgb == c).map(|d| d.name)
}

/// Price of an appearance-only look unlock for a gear part.
pub fn look_price(slot: Slot, variant: u16) -> u32 {
    let req = def_for_part(slot, variant).map_or(1, |d| u32::from(d.level_req));
    let slot_base = match slot {
        Slot::Weapon => 90,
        Slot::Cape => 80,
        Slot::Headgear => 70,
        Slot::Top => 70,
        _ => 60,
    };
    slot_base + 25 * req
}

/// Every gear look that can be unlocked in the shop.
pub fn all_looks() -> Vec<(Slot, u16)> {
    GEAR_LOOK_SLOTS
        .iter()
        .flat_map(|&s| (1..=part_variants(s)).map(move |v| (s, v)))
        .chain(
            ranged_gear_looks()
                .chain(magic_gear_looks())
                .map(|v| (Slot::Weapon, v)),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::paperdoll::DYES;
    use std::collections::BTreeSet;

    #[test]
    fn catalogue_is_consistent() {
        let ids: BTreeSet<_> = DYE_CATALOG.iter().map(|d| d.id).collect();
        assert_eq!(ids.len(), DYE_CATALOG.len(), "unique ids");
        let colours: BTreeSet<_> = DYE_CATALOG
            .iter()
            .map(|d| (d.rgb.r, d.rgb.g, d.rgb.b))
            .collect();
        assert_eq!(colours.len(), DYE_CATALOG.len(), "unique colours");
        // Free dyes are exactly the original palette, in order.
        let free: Vec<_> = free_dyes().map(|d| d.rgb).collect();
        assert_eq!(free, DYES.to_vec());
        assert!(DYE_CATALOG.len() >= 48, "plenty of dyes");
        assert!(DYE_CATALOG.iter().any(|d| d.source == Reward));
        assert!(DYE_CATALOG.iter().any(|d| d.source == Craft));
    }

    #[test]
    fn unlocks_extend_the_cycle() {
        let mut un = BTreeSet::new();
        assert_eq!(usable_dye_colours(&un).len(), DYES.len());
        un.insert("crimson".to_owned());
        un.insert("bogus".to_owned());
        let c = usable_dye_colours(&un);
        assert_eq!(c.len(), DYES.len() + 1);
        assert_eq!(dye_name(c[DYES.len()]), Some("Crimson"));
    }

    #[test]
    fn looks_have_prices() {
        let all = all_looks();
        assert_eq!(all.len(), 10 + 10 + 8 + 5 + 8 + 21 + 21);
        // A forged look costs by the level of the weapon it belongs to.
        assert!(look_price(Slot::Weapon, 47) > look_price(Slot::Weapon, 35));
        assert!(look_price(Slot::Weapon, 8) > look_price(Slot::Weapon, 1));
    }
}
