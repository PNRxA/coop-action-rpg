//! Item database (game content) and item instances.
//!
//! Definitions are static data; ids are stable because they are saved. The id scheme groups
//! them: weapons `100 + variant` (training
//! weapons `110 + v`; ranged weapons 131-133, their training versions 134-136: looks 33-35; focuses
//! 141-143, training 144-146: looks 57-59), headgear `200 + v`, tops `300 + v`, bottoms `400 + v`, capes
//! `500 + v`, trinkets `600 + n`, relics `700 + n` and Lorestones `800 + n` (kit data), movement
//! unlocks `850 + n`, potions `900 + n`, materials `950 + n`; professions (`godot/data/
//! professions.json`): gathered materials `1000-1099`, refined `1100-1199`, meals `1200-1299`,
//! tonics / coatings / bombs `1300-1349`, recipe notes `1350-1399`, crafted weapons `1400-1499`,
//! crafted armour `1500-1599`; what only mini-bosses leave `1601-1616` (`logic/mini_gear.rs`),
//! named gear from `1701` (`logic/named/`). Equippable items for an
//! appearance slot show the part variant with the same number (weapon 103 shows `weapon_03`).
//!
//! An [`Item`] is a definition id plus per-instance rolls: rarity, item level and affixes.

use coop_protocol::{EquipSlot, Rarity, Slot};
use serde::{Deserialize, Serialize};

use super::stats::{Stat, StatBlock, WeaponClass};

pub type DefId = u16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PotionEffect {
    /// Restores this percentage of max HP.
    Heal(i32),
    /// Attack +`pct`% for `secs` seconds.
    Fury { pct: i32, secs: f32 },
    /// A professions consumable (meal, coating, bomb, recipe note) by item id
    /// (`godot/data/professions.json`).
    Prof(DefId),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemKind {
    Equip {
        slot: EquipSlot,
        class: Option<WeaponClass>,
    },
    Potion(PotionEffect),
    Material,
    /// A relic (passive equippable, `logic/kit/relic.rs`): its number in `relics.json`.
    Relic(u16),
    /// Using it teaches the ability with this number (`abilities.json`).
    Lorestone(u8),
    /// Using it unlocks a movement ability for this character.
    Unlock(MoveUnlock),
    /// A treasure chart, or a scrap of one (`logic/charts`): using it unfolds it, or pieces one together.
    Chart,
}

/// Movement abilities unlocked by items (or levels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveUnlock {
    WallJump,
    DoubleJump,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemDef {
    pub id: DefId,
    pub name: &'static str,
    pub kind: ItemKind,
    pub level_req: u16,
    /// Stats of a common one at item level `base_level`.
    pub base: &'static [(Stat, i32)],
    /// The item level `base` is written for: 1 for the looted catalogue below, the level it is
    /// worn at for forged gear (`professions.json` `req`), or the one it is made at when that is
    /// higher (`level`: Combat stops at 50, the zones don't). [`level_mul`] scales from here, so
    /// a level counts once.
    pub base_level: u16,
    /// Appearance part variant shown when equipped.
    pub visual: Option<(Slot, u16)>,
    pub max_stack: u16,
    pub blurb: &'static str,
}

impl ItemDef {
    pub fn equip_slot(&self) -> Option<EquipSlot> {
        match self.kind {
            ItemKind::Equip { slot, .. } => Some(slot),
            _ => None,
        }
    }

    pub fn weapon_class(&self) -> Option<WeaponClass> {
        match self.kind {
            ItemKind::Equip { class, .. } => class,
            _ => None,
        }
    }

    /// The item level a new one has in the hands of a character of `level`.
    pub fn made_at(&self, level: u16) -> u16 {
        if super::named::of(self.id).is_some() {
            // (Their tables are written for the best forged level; they come at any.)
            return level.max(self.level_req).max(1);
        }
        level.max(self.level_req).max(self.base_level).max(1)
    }

    pub fn stackable(&self) -> bool {
        self.max_stack > 1
    }

    /// Category order used by sorting and short labels.
    pub fn category(&self) -> u8 {
        match self.kind {
            ItemKind::Equip { slot, .. } => slot as u8,
            ItemKind::Relic(_) => 15,
            ItemKind::Potion(_) => 20,
            ItemKind::Lorestone(_) => 22,
            ItemKind::Unlock(_) => 24,
            ItemKind::Chart => 26,
            ItemKind::Material => 30,
        }
    }
}

use Stat::MoveSpeed as SPD;
use Stat::{Attack as ATK, Crit as CRIT, DashCooldown as DASH, Defence as DEF, MaxHp as HP};

const fn weapon(
    v: u16,
    name: &'static str,
    class: WeaponClass,
    req: u16,
    base: &'static [(Stat, i32)],
    blurb: &'static str,
) -> ItemDef {
    ItemDef {
        id: 100 + v,
        name,
        kind: ItemKind::Equip {
            slot: EquipSlot::Weapon,
            class: Some(class),
        },
        level_req: req,
        base,
        base_level: 1,
        visual: Some((Slot::Weapon, v)),
        max_stack: 1,
        blurb,
    }
}

/// A training weapon: level 1, weak, sold by the merchant, so every weapon class (and so every
/// weapon skill) can be trained from the start. Same look as the class's real weapon (`v`);
/// ids `STARTER_WEAPONS` (110 + v); never rolled as loot or rotating stock.
const fn starter_weapon(
    v: u16,
    name: &'static str,
    class: WeaponClass,
    base: &'static [(Stat, i32)],
) -> ItemDef {
    ItemDef {
        id: 110 + v,
        name,
        kind: ItemKind::Equip {
            slot: EquipSlot::Weapon,
            class: Some(class),
        },
        level_req: 1,
        base,
        base_level: 1,
        visual: Some((Slot::Weapon, v)),
        max_stack: 1,
        blurb: STARTER_BLURB,
    }
}

const STARTER_BLURB: &str =
    "A training weapon: light, blunted, cheap. Learn the moves, then find a real one.";

/// A ranged weapon: its look (`v`) is not its id - 100, as the melee ones' are.
const fn ranged_weapon(
    id: DefId,
    v: u16,
    name: &'static str,
    class: WeaponClass,
    req: u16,
    base: &'static [(Stat, i32)],
    blurb: &'static str,
) -> ItemDef {
    ItemDef {
        id,
        name,
        kind: ItemKind::Equip {
            slot: EquipSlot::Weapon,
            class: Some(class),
        },
        level_req: req,
        base,
        base_level: 1,
        visual: Some((Slot::Weapon, v)),
        max_stack: 1,
        blurb,
    }
}

/// Ids of the training weapons (one per class except the short blade, whose real weapon is
/// already level 1).
pub const STARTER_WEAPONS: std::ops::RangeInclusive<DefId> = 112..=118;
pub const STARTER_RANGED: std::ops::RangeInclusive<DefId> = 134..=136;
pub const STARTER_MAGIC: std::ops::RangeInclusive<DefId> = 144..=146;

impl ItemDef {
    /// Training weapons are only bought (never loot / rotating stock).
    pub fn is_starter(&self) -> bool {
        STARTER_WEAPONS.contains(&self.id)
            || STARTER_RANGED.contains(&self.id)
            || STARTER_MAGIC.contains(&self.id)
    }
}

const fn gear(
    slot: EquipSlot,
    v: u16,
    name: &'static str,
    req: u16,
    base: &'static [(Stat, i32)],
) -> ItemDef {
    let (id_base, vis) = match slot {
        EquipSlot::Head => (200, Some(Slot::Headgear)),
        EquipSlot::Body => (300, Some(Slot::Top)),
        EquipSlot::Legs => (400, Some(Slot::Bottom)),
        EquipSlot::Back => (500, Some(Slot::Cape)),
        EquipSlot::Trinket => (600, None),
        EquipSlot::Weapon => (100, Some(Slot::Weapon)),
    };
    ItemDef {
        id: id_base + v,
        name,
        kind: ItemKind::Equip { slot, class: None },
        level_req: req,
        base,
        base_level: 1,
        visual: match vis {
            Some(s) => Some((s, v)),
            None => None,
        },
        max_stack: 1,
        blurb: "",
    }
}

impl ItemDef {
    /// Shows picture `v` of its slot instead of the one with its number.
    const fn drawn_as(mut self, v: u16) -> Self {
        if let Some((slot, _)) = self.visual {
            self.visual = Some((slot, v));
        }
        self
    }
}

const fn potion(n: u16, name: &'static str, effect: PotionEffect, blurb: &'static str) -> ItemDef {
    ItemDef {
        id: 900 + n,
        name,
        kind: ItemKind::Potion(effect),
        level_req: 1,
        base: &[],
        base_level: 1,
        visual: None,
        max_stack: 20,
        blurb,
    }
}

const fn unlock(n: u16, name: &'static str, what: MoveUnlock, blurb: &'static str) -> ItemDef {
    ItemDef {
        id: 850 + n,
        name,
        kind: ItemKind::Unlock(what),
        level_req: 1,
        base: &[],
        base_level: 1,
        visual: None,
        max_stack: 1,
        blurb,
    }
}

const fn material(n: u16, name: &'static str, blurb: &'static str) -> ItemDef {
    ItemDef {
        id: 950 + n,
        name,
        kind: ItemKind::Material,
        level_req: 1,
        base: &[],
        base_level: 1,
        visual: None,
        max_stack: 99,
        blurb,
    }
}

use EquipSlot::{Back, Body, Head, Legs, Trinket};
use WeaponClass::*;

pub const RED_TONIC: DefId = 901;
pub const HEARTY_DRAUGHT: DefId = 902;
pub const EMBER_ELIXIR: DefId = 903;
pub const BRIMMING_FLASK: DefId = 904;
pub const WRATH_TINCTURE: DefId = 905;
pub const CRAWLER_SHELL: DefId = 951;
pub const GLIMMER_DUST: DefId = 952;
pub const MOSS_TUFT: DefId = 953;
pub const ROOT_FIBRE: DefId = 954;
pub const COPPER_ORE: DefId = 955;
pub const IRON_ORE: DefId = 956;
pub const PRISM_SHARD: DefId = 957;
pub const AMBER_BEAD: DefId = 958;
pub const WINGSCALE: DefId = 959;
pub const BLOOM_SEED: DefId = 960;
pub const HORN_CHIP: DefId = 961;
pub const LURK_SILK: DefId = 962;
pub const LANTERN_CORE: DefId = 963;
pub const STARSTEEL_ORE: DefId = 964;
pub const SUNSTONE: DefId = 965;
pub const TIDESTONE: DefId = 966;
pub const VERDANT_GEM: DefId = 967;
pub const DUSKSTONE: DefId = 968;
pub const SCRAP_BUNDLE: DefId = 969;
pub const RESONANT_EMBER: DefId = 970;
pub const GALEFEATHER: DefId = 971;
pub const REEL_LINE: DefId = 972;
pub const WARD_SHARD: DefId = 973;
pub const HUSH_REED: DefId = 974;
pub const SOUGH_PEARL: DefId = 975;
pub const LURE_FILAMENT: DefId = 976;
pub const BALLAST_PLATE: DefId = 977;
pub const STING_THREAD: DefId = 978;
pub const INK_SAC: DefId = 979;
pub const FERRY_TOLL: DefId = 980;
pub const CHOIR_SHELL: DefId = 981;
pub const FALSELIGHT_LENS: DefId = 982;
pub const THUD_LEAD: DefId = 983;
pub const GLINT_PINION: DefId = 984;
pub const LACUNA_SCRAP: DefId = 985;
pub const KEYSTONE_CHIP: DefId = 986;
pub const LODE_HEART: DefId = 987;
pub const OXBLOOD_LINE: DefId = 988;
pub const ASSAY_WEIGHT: DefId = 989;
pub const COUNTERPOISE_EYE: DefId = 990;
pub const DUST_SKEIN: DefId = 991;
pub const DOUSER_CONE: DefId = 992;
pub const LINEN_HEM: DefId = 993;
pub const CASTOR_WHEEL: DefId = 994;
pub const BENT_PINS: DefId = 995;
pub const JACKS_HAMMER: DefId = 996;
pub const TALLBOY_HANDLE: DefId = 997;
pub const CARETAKERS_KEY: DefId = 998;
pub const MOSSGRIP_CLAWS: DefId = 851;
pub const UPDRAFT_PLUME: DefId = 852;

/// The item catalogue. Append only; never reuse an id.
pub const ITEM_DB: &[ItemDef] = &[
    // Weapons: one per weapon art variant (1..=8).
    weapon(
        1,
        "Brindle Shortblade",
        ShortBlade,
        1,
        &[(ATK, 3)],
        "Balanced and forgiving.",
    ),
    weapon(
        2,
        "Wayfarer Longblade",
        LongBlade,
        3,
        &[(ATK, 5)],
        "Longer arc, slower swing.",
    ),
    weapon(
        3,
        "Quarrybreaker Maul",
        Hammer,
        5,
        &[(ATK, 7), (DEF, 1)],
        "Slow. Sends foes flying.",
    ),
    weapon(
        4,
        "Reedline Pike",
        Spear,
        4,
        &[(ATK, 5)],
        "Hits from far away.",
    ),
    weapon(
        5,
        "Needlefang Dagger",
        Dagger,
        2,
        &[(ATK, 3), (CRIT, 5)],
        "Very quick jabs.",
    ),
    weapon(6, "Thornbark Hatchet", Axe, 3, &[(ATK, 6)], "Heavy chops."),
    weapon(
        7,
        "Ashwood Staff",
        Staff,
        6,
        &[(ATK, 5), (HP, 6)],
        "Wide sweeps, strong shove.",
    ),
    weapon(
        8,
        "Gloamreap Scythe",
        Scythe,
        9,
        &[(ATK, 8), (CRIT, 3)],
        "Long, deadly reach.",
    ),
    // Headgear (1..=10).
    gear(Head, 1, "Burlap Hood", 1, &[(HP, 4)]).drawn_as(4),
    gear(Head, 2, "Leafweave Wreath", 1, &[(HP, 3), (DEF, 1)]).drawn_as(10),
    gear(Head, 3, "Tinker's Goggles", 3, &[(CRIT, 3), (DEF, 1)]).drawn_as(8),
    gear(Head, 4, "Riveted Helm", 4, &[(DEF, 3), (HP, 4)]).drawn_as(3),
    gear(Head, 5, "Feathered Cap", 5, &[(SPD, 4), (HP, 4)]).drawn_as(1),
    gear(Head, 6, "Duskwool Headband", 6, &[(CRIT, 3), (HP, 8)]).drawn_as(5),
    gear(Head, 7, "Toadstool Cap", 8, &[(DEF, 4), (ATK, 1), (HP, 6)]),
    gear(Head, 8, "Lanternbearer Hat", 9, &[(HP, 14), (DASH, 4)]).drawn_as(2),
    gear(Head, 9, "Crested Visor", 11, &[(DEF, 6), (HP, 10)]),
    gear(
        Head,
        10,
        "Starglass Circlet",
        12,
        &[(CRIT, 6), (ATK, 2), (HP, 8)],
    )
    .drawn_as(6),
    // Tops (1..=10).
    gear(Body, 1, "Linen Shirt", 1, &[(HP, 5)]),
    gear(Body, 2, "Quilted Gambeson", 2, &[(HP, 6), (DEF, 1)]),
    gear(Body, 3, "Patchleather Vest", 3, &[(HP, 6), (DEF, 2)]).drawn_as(5),
    gear(Body, 4, "Ringmail Shirt", 5, &[(HP, 8), (DEF, 3)]).drawn_as(7),
    gear(Body, 5, "Wanderer's Coat", 6, &[(HP, 10), (SPD, 3)]).drawn_as(9),
    gear(
        Body,
        6,
        "Scalehide Jerkin",
        7,
        &[(HP, 10), (DEF, 3), (CRIT, 2)],
    )
    .drawn_as(10),
    gear(Body, 7, "Bramble Tabard", 8, &[(HP, 12), (ATK, 2)]).drawn_as(6),
    gear(Body, 8, "Ironleaf Wrap", 10, &[(HP, 14), (DEF, 5)]),
    gear(
        Body,
        9,
        "Emberthread Robe",
        11,
        &[(HP, 12), (ATK, 3), (CRIT, 3)],
    )
    .drawn_as(4),
    gear(
        Body,
        10,
        "Bastion Plate",
        12,
        &[(HP, 20), (DEF, 7), (SPD, -4)],
    )
    .drawn_as(3),
    // Bottoms (1..=8).
    gear(Legs, 1, "Plain Trousers", 1, &[(SPD, 2)]),
    gear(Legs, 2, "Roamer's Skirt", 2, &[(SPD, 4), (HP, 2)]).drawn_as(6),
    gear(Legs, 3, "Hempcord Breeches", 3, &[(SPD, 3), (DEF, 1)]).drawn_as(4),
    gear(Legs, 4, "Studded Greaves", 5, &[(DEF, 3), (HP, 4)]).drawn_as(5),
    gear(Legs, 5, "Marsh Waders", 6, &[(HP, 8), (DEF, 2)]).drawn_as(2),
    gear(Legs, 6, "Scout Tights", 8, &[(SPD, 8), (DASH, 4)]).drawn_as(7),
    gear(Legs, 7, "Banded Kilt", 10, &[(DEF, 5), (HP, 8)]).drawn_as(3),
    gear(
        Legs,
        8,
        "Windstep Slacks",
        12,
        &[(SPD, 10), (DASH, 6), (CRIT, 2)],
    ),
    // Capes (1..=5).
    gear(Back, 1, "Tattered Mantle", 2, &[(DASH, 5)]).drawn_as(2),
    gear(Back, 2, "Swiftwind Scarf", 4, &[(DASH, 6), (SPD, 3)]).drawn_as(3),
    gear(Back, 3, "Mossback Shroud", 6, &[(DASH, 5), (HP, 8)]).drawn_as(1),
    gear(Back, 4, "Ravenfeather Cape", 9, &[(DASH, 8), (CRIT, 3)]),
    gear(
        Back,
        5,
        "Dawnflare Mantle",
        12,
        &[(DASH, 10), (SPD, 5), (ATK, 2)],
    ),
    // Trinkets (no visual).
    gear(Trinket, 1, "Copper Charm", 1, &[(CRIT, 3)]),
    gear(Trinket, 2, "Mossy Pebble", 3, &[(HP, 8)]),
    gear(Trinket, 3, "Glintstone Ring", 6, &[(ATK, 2), (CRIT, 3)]),
    // Consumables.
    potion(
        1,
        "Red Tonic",
        PotionEffect::Heal(35),
        "Restores 35% of max HP.",
    ),
    potion(
        2,
        "Hearty Draught",
        PotionEffect::Heal(75),
        "Restores 75% of max HP.",
    ),
    potion(
        3,
        "Ember Elixir",
        PotionEffect::Fury {
            pct: 30,
            secs: 20.0,
        },
        "+30% Attack for 20 seconds.",
    ),
    // Materials.
    material(
        1,
        "Crawler Shell",
        "A cracked carapace. Someone may want these.",
    ),
    material(2, "Glimmer Dust", "Faintly glowing powder."),
    // Economy update: stronger brews and a material per biome / enemy kind.
    potion(
        4,
        "Brimming Flask",
        PotionEffect::Heal(100),
        "Restores all of your HP.",
    ),
    potion(
        5,
        "Wrath Tincture",
        PotionEffect::Fury {
            pct: 50,
            secs: 25.0,
        },
        "+50% Attack for 25 seconds.",
    ),
    material(3, "Moss Tuft", "Springy ruin moss. Brews and dyes."),
    material(4, "Rootwound Fibre", "Tough root strands for bindings."),
    material(5, "Copper Ore", "Soft ore from the old ruins."),
    material(6, "Iron Ore", "Common forge ore."),
    material(7, "Prism Shard", "A splinter of cave crystal."),
    material(8, "Amber Bead", "Old resin with a warm glow."),
    material(9, "Wingscale", "Powdery scales from a gloam moth."),
    material(10, "Bloom Seed", "Hard seed spat by a bloomspitter."),
    material(11, "Horn Chip", "A flake of stonehorn tusk."),
    material(12, "Lurk Silk", "Sticky thread from a driplurk."),
    material(13, "Lantern Core", "Still warm. Hums faintly."),
    material(14, "Starsteel Ore", "Deep ore that rings when struck."),
    material(15, "Sunstone", "A gem the colour of embers."),
    material(16, "Tidestone", "A cool blue gem."),
    material(17, "Verdant Gem", "A green gem with a leaf inside."),
    material(18, "Duskstone", "A violet gem that drinks light."),
    material(19, "Scrap Bundle", "Salvaged straps, rivets and plates."),
    material(
        20,
        "Resonant Ember",
        "Essence left when fine gear is salvaged.",
    ),
    // The Galewell (act 4): one material per new enemy kind and the Soughmother's pearl.
    material(
        21,
        "Galefeather",
        "A galeshrike's flight feather. It tugs toward the wind.",
    ),
    material(
        22,
        "Reel Line",
        "Barbed line from a reelhook's spool. Very hard to snap.",
    ),
    material(
        23,
        "Ward Shard",
        "A chip of a cairnwarden's carved ward. Still faintly humming.",
    ),
    material(
        24,
        "Hush Reed",
        "A hushpiper's reed. Blow it and the air goes quiet.",
    ),
    material(
        25,
        "Sough Pearl",
        "A pearl of the Soughmother's breath, cold as the deep.",
    ),
    // The Slackwater (act 5): one material per new enemy kind and the Falselight's lens.
    material(
        26,
        "Lure Filament",
        "The wick of a wicklure. It still tries to look welcoming.",
    ),
    material(
        27,
        "Ballast Plate",
        "A plate of ballastback shell, heavier than it has any right to be.",
    ),
    material(
        28,
        "Sting Thread",
        "A knelljelly's trailing thread. Strong as rope, and it hums.",
    ),
    material(
        29,
        "Ink Sac",
        "Cold black ink. It finds the one clean thing you own.",
    ),
    material(
        30,
        "Ferry Toll",
        "A holed brass coin, paid to a ferryman who never spent it.",
    ),
    material(
        31,
        "Choir Shell",
        "Hold it to your ear: not the sea, but somebody humming.",
    ),
    material(
        32,
        "Falselight Lens",
        "A slab of lighthouse glass. It shines a little to one side of the truth.",
    ),
    // The Plumbless (act 6): one material per new enemy kind, the Assayer's weight and the
    // Counterpoise's eye.
    material(
        33,
        "Thud Lead",
        "A thudkin's belly. Put it down and it shuffles until it's level.",
    ),
    material(
        34,
        "Glint Pinion",
        "A feather of starlight and spite. It points at whoever is furthest away.",
    ),
    material(
        35,
        "Lacuna Scrap",
        "A piece of nobody. Fold it in half and there is less of it than there should be.",
    ),
    material(
        36,
        "Keystone Chip",
        "It held a street up once. It would like to be asked again.",
    ),
    material(
        37,
        "Lode Heart",
        "The heaviest thing in your bag. The bag has noticed.",
    ),
    material(
        38,
        "Oxblood Line",
        "Red waxed cord from a splicer. It ties itself, if you let it.",
    ),
    material(
        39,
        "Assay Weight",
        "One of the Assay's own. Stamped 'exactly', with no number.",
    ),
    material(
        40,
        "Counterpoise Eye",
        "It looks at you, and then a little to one side, for comparison.",
    ),
    // The Eaves (act 7): one material per new enemy kind, the Tallboy's handle and the Caretaker's key.
    material(
        41,
        "Dust Skein",
        "Fluff, spun by nobody. It weighs what a week weighs.",
    ),
    material(
        42,
        "Douser's Cone",
        "Dented tin. Hold it to your ear and it says: that will do.",
    ),
    material(
        43,
        "Linen Hem",
        "Cut from a swathe. Something is still folded into it, politely.",
    ),
    material(
        44,
        "Castor Wheel",
        "It turns up wherever you put it down, a little further left.",
    ),
    material(
        45,
        "Bent Pins",
        "A pincushion's. It has thought of a use for every one of them.",
    ),
    material(
        46,
        "Jack's Hammer",
        "Every four seconds it wants to be somewhere.",
    ),
    material(
        47,
        "Tallboy Handle",
        "Brass, and worn on one side. Somebody was left-handed.",
    ),
    material(
        48,
        "Caretaker's Key",
        "One of a hundred. The label says: spare.",
    ),
    // Movement unlocks (850 + n): used from the bag, saved per character.
    unlock(
        1,
        "Mossgrip Claws",
        MoveUnlock::WallJump,
        "Hooked climbing claws: jump off walls while sliding down them.",
    ),
    unlock(
        2,
        "Updraft Plume",
        MoveUnlock::DoubleJump,
        "A plume that rides its own wind: jump again in mid-air.",
    ),
    // Training weapons (110 + n): every class from level 1 (appended; see `starter_weapon`).
    starter_weapon(2, "Training Longblade", LongBlade, &[(ATK, 2)]),
    starter_weapon(3, "Training Maul", Hammer, &[(ATK, 3)]),
    starter_weapon(4, "Training Pike", Spear, &[(ATK, 2)]),
    starter_weapon(5, "Training Dagger", Dagger, &[(ATK, 1), (CRIT, 3)]),
    starter_weapon(6, "Training Hatchet", Axe, &[(ATK, 2)]),
    starter_weapon(7, "Training Staff", Staff, &[(ATK, 2), (HP, 2)]),
    starter_weapon(8, "Training Scythe", Scythe, &[(ATK, 2)]),
    // Ranged weapons (docs/RANGED.md): 131-133, their training versions 134-136.
    ranged_weapon(
        131,
        33,
        "Withy Bow",
        Bow,
        2,
        &[(ATK, 3), (CRIT, 2)],
        "Bends easily, forgives less.",
    ),
    ranged_weapon(
        132,
        34,
        "Millwright's Arbalest",
        Arbalest,
        5,
        &[(ATK, 9)],
        "Built to lift grain. It lifts most things.",
    ),
    ranged_weapon(
        133,
        35,
        "Drover's Sling",
        Sling,
        3,
        &[(ATK, 5)],
        "A strip of hide and an opinion about angles.",
    ),
    ranged_weapon(
        134,
        33,
        "Training Bow",
        Bow,
        1,
        &[(ATK, 1), (CRIT, 1)],
        "For practice. Every press is an arrow: keep moving.",
    ),
    ranged_weapon(
        135,
        34,
        "Training Arbalest",
        Arbalest,
        1,
        &[(ATK, 3)],
        "For practice. Hold to draw: one heavy bolt.",
    ),
    ranged_weapon(
        136,
        35,
        "Training Sling",
        Sling,
        1,
        &[(ATK, 2)],
        "For practice. Hold to wind up: stones skip off walls.",
    ),
    // Focuses (docs/MAGIC.md): 141-143, their training versions 144-146.
    ranged_weapon(
        141,
        57,
        "Fenlight Lamp",
        Wisplamp,
        2,
        &[(ATK, 5)],
        "Something lives in it. It likes to be let out.",
    ),
    ranged_weapon(
        142,
        58,
        "Carder's Spindle",
        Spindle,
        3,
        &[(ATK, 4), (CRIT, 2)],
        "Spins wool, gossip and trouble into one thread.",
    ),
    ranged_weapon(
        143,
        59,
        "Chandler's Censer",
        Censer,
        5,
        &[(ATK, 5), (HP, 4)],
        "Smells of tallow. Everything near it does, afterwards.",
    ),
    ranged_weapon(
        144,
        57,
        "Training Wisplamp",
        Wisplamp,
        1,
        &[(ATK, 2)],
        "For practice. Hold attack and steer the light; let go to call it home.",
    ),
    ranged_weapon(
        145,
        58,
        "Training Spindle",
        Spindle,
        1,
        &[(ATK, 1), (CRIT, 1)],
        "For practice. Tie knots, then hold and let go to pull them tight.",
    ),
    ranged_weapon(
        146,
        59,
        "Training Censer",
        Censer,
        1,
        &[(ATK, 2)],
        "For practice. Lob coals where foes will walk; hold and let go to flare them.",
    ),
];

pub fn item_def(id: DefId) -> Option<&'static ItemDef> {
    ITEM_DB
        .iter()
        .find(|d| d.id == id)
        .or_else(|| super::kit::kit_item_def(id))
        .or_else(|| super::prof::prof_item_def(id))
        .or_else(|| super::mini_gear::of(id).map(|g| &g.def))
        .or_else(|| super::charts::DEFS.iter().find(|d| d.id == id))
        .or_else(|| super::named::of(id).map(|p| &p.def))
}

/// Icon atlas key (`assets/ui/ui.json`) for items whose icon isn't derived from their look or
/// name (economy materials, new brews, trinkets).
pub fn icon_hint(id: DefId) -> Option<&'static str> {
    Some(match id {
        BRIMMING_FLASK => "potion_great",
        WRATH_TINCTURE => "potion_wrath",
        ROOT_FIBRE => "mat_fibre",
        COPPER_ORE => "ore_copper",
        IRON_ORE => "ore_iron",
        PRISM_SHARD => "mat_crystal",
        AMBER_BEAD => "mat_amber",
        WINGSCALE => "mat_wing",
        BLOOM_SEED => "drop_spitter_seed",
        HORN_CHIP => "drop_horn",
        LURK_SILK => "drop_silk",
        LANTERN_CORE => "drop_colossus_core",
        STARSTEEL_ORE => "ore_mythril",
        SUNSTONE => "gem_ruby",
        TIDESTONE => "gem_sapphire",
        VERDANT_GEM => "gem_emerald",
        DUSKSTONE => "gem_amethyst",
        SCRAP_BUNDLE => "mat_scrap",
        RESONANT_EMBER => "mat_ember",
        GALEFEATHER => "mat_galefeather",
        REEL_LINE => "mat_reel_line",
        WARD_SHARD => "mat_ward_shard",
        HUSH_REED => "mat_hush_reed",
        SOUGH_PEARL => "mat_sough_pearl",
        LURE_FILAMENT => "mat_lure_filament",
        BALLAST_PLATE => "mat_ballast_plate",
        STING_THREAD => "mat_sting_thread",
        INK_SAC => "mat_ink_sac",
        FERRY_TOLL => "mat_ferry_toll",
        CHOIR_SHELL => "mat_choir_shell",
        FALSELIGHT_LENS => "mat_falselight_lens",
        THUD_LEAD => "mat_thud_lead",
        GLINT_PINION => "mat_glint_pinion",
        LACUNA_SCRAP => "mat_lacuna_scrap",
        KEYSTONE_CHIP => "mat_keystone_chip",
        LODE_HEART => "mat_lode_heart",
        OXBLOOD_LINE => "mat_oxblood_line",
        ASSAY_WEIGHT => "mat_assay_weight",
        COUNTERPOISE_EYE => "mat_counterpoise_eye",
        DUST_SKEIN => "mat_dust_skein",
        DOUSER_CONE => "mat_dousers_cone",
        LINEN_HEM => "mat_linen_hem",
        CASTOR_WHEEL => "mat_castor_wheel",
        BENT_PINS => "mat_bent_pins",
        JACKS_HAMMER => "mat_jacks_hammer",
        TALLBOY_HANDLE => "mat_tallboy_handle",
        CARETAKERS_KEY => "mat_caretakers_key",
        MOSSGRIP_CLAWS => "unlock_wall_jump",
        UPDRAFT_PLUME => "unlock_double_jump",
        super::charts::SCRAP => "chart_scrap",
        super::charts::CHART => "chart",
        601 => "trinket_01",
        602 => "trinket_02",
        603 => "trinket_03",
        _ => {
            return super::prof::prof()
                .icon(id)
                .or_else(|| super::mini_gear::of(id).map(|g| g.icon))
                .or_else(|| super::named::of(id).map(|p| p.icon));
        }
    })
}

/// Equippable item showing appearance part `variant` in `slot`, if any (the plain one first;
/// the higher ranged tiers' looks belong to forged gear).
pub fn def_for_part(slot: Slot, variant: u16) -> Option<&'static ItemDef> {
    ITEM_DB
        .iter()
        .chain(super::prof::prof().defs())
        .find(|d| d.visual == Some((slot, variant)))
}

/// Weapon looks that ranged gear shows (33-47: three families, tiers I to V; 54-56: tier VI, 95-97:
/// tier VII; other looks came between). Unlike melee's (every tier shows the look of its family), each tier has
/// its own.
pub fn ranged_gear_looks() -> impl Iterator<Item = u16> {
    (33..=47).chain(54..=56).chain(95..=97)
}

/// Weapon looks that focuses show (57-74: three families, tiers I to VI; 98-100: tier VII).
pub fn magic_gear_looks() -> impl Iterator<Item = u16> {
    (57..=74).chain(98..=100)
}

/// Whether some gear shows this look (so it can be owned as a gear look).
pub fn is_gear_look(slot: Slot, variant: u16) -> bool {
    (1..=part_variants(slot)).contains(&variant)
        || (slot == Slot::Weapon
            && ranged_gear_looks()
                .chain(magic_gear_looks())
                .any(|v| v == variant))
}

/// Number of art variants per appearance slot (the asset spec's target set; ranged weapons'
/// looks come on top, see [`ranged_gear_looks`]).
pub const fn part_variants(slot: Slot) -> u16 {
    match slot {
        Slot::Hair | Slot::Headgear | Slot::Top => 10,
        Slot::Face | Slot::Bottom | Slot::Weapon => 8,
        Slot::Cape => 5,
        Slot::Body => 2,
        // Cosmetic-only slots have no gear (see `cosmetic_catalog`).
        Slot::Brows | Slot::Mouth | Slot::FaceAcc | Slot::Hip => 0,
    }
}

/// Rarity colour as RGB (UI, drop visuals).
pub const fn rarity_rgb(r: Rarity) -> [u8; 3] {
    match r {
        Rarity::Common => [220, 220, 220],
        Rarity::Uncommon => [100, 220, 110],
        Rarity::Rare => [90, 160, 255],
        Rarity::Epic => [200, 110, 255],
        Rarity::Legendary => [255, 170, 60],
    }
}

pub const fn rarity_name(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "Common",
        Rarity::Uncommon => "Uncommon",
        Rarity::Rare => "Rare",
        Rarity::Epic => "Epic",
        Rarity::Legendary => "Legendary",
    }
}

/// The level curve of base stats, percent of item level 1: +6 points per level.
pub const fn level_pct(ilvl: u16) -> i32 {
    100 + 6 * (if ilvl > 1 { ilvl as i32 - 1 } else { 0 })
}

/// Base stat multiplier for rarity, percent.
pub const fn rarity_base_pct(r: Rarity) -> i32 {
    match r {
        Rarity::Common => 100,
        Rarity::Uncommon => 110,
        Rarity::Rare => 120,
        Rarity::Epic => 135,
        Rarity::Legendary => 150,
    }
}

/// Number of rolled affixes for a rarity.
pub const fn affix_count(r: Rarity) -> usize {
    match r {
        Rarity::Common => 0,
        Rarity::Uncommon => 1,
        Rarity::Rare => 2,
        Rarity::Epic | Rarity::Legendary => 3,
    }
}

/// A rolled bonus on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Affix {
    pub stat: Stat,
    pub value: i32,
}

fn one() -> u16 {
    1
}

/// A concrete item (or stack).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub def: DefId,
    #[serde(default)]
    pub rarity: Rarity,
    #[serde(default = "one")]
    pub ilvl: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affixes: Vec<Affix>,
    #[serde(default = "one")]
    pub count: u16,
    /// Forge upgrades applied (+1..+N); each one also raised `ilvl` by one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub upgrades: u8,
    /// What a treasure chart shows (docs/CHARTS.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart: Option<Box<super::charts::Chart>>,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

impl Item {
    /// A plain common item (or a stack of `count`). Kit items (relics, Lorestones) get their
    /// fixed rarity.
    pub fn new(def: DefId, count: u16) -> Self {
        Self {
            def,
            rarity: super::kit::kit_item_rarity(def).unwrap_or(Rarity::Common),
            ilvl: 1,
            affixes: Vec::new(),
            count: count.max(1),
            upgrades: 0,
            chart: None,
        }
    }

    pub fn def(&self) -> Option<&'static ItemDef> {
        item_def(self.def)
    }

    pub fn is_valid(&self) -> bool {
        self.def().is_some() && self.count > 0
    }

    /// Whether `other` can merge into this stack.
    pub fn stacks_with(&self, other: &Item) -> bool {
        self.def == other.def
            && self.def().is_some_and(ItemDef::stackable)
            && self.rarity == other.rarity
            && self.affixes == other.affixes
            && self.upgrades == other.upgrades
            && self.chart == other.chart
    }

    pub fn level_req(&self) -> u16 {
        self.def().map_or(1, |d| d.level_req)
    }

    /// Total stat modifiers this item grants when equipped: its base stats, times its rarity,
    /// times the level curve from the level the base stats are written for
    /// ([`ItemDef::base_level`]) to its item level, plus its affixes as rolled.
    pub fn stats(&self) -> StatBlock {
        let Some(def) = self.def() else {
            return StatBlock::default();
        };
        let mut s = StatBlock::of(def.base)
            .scaled(rarity_base_pct(self.rarity))
            .scaled_ratio(level_pct(self.ilvl), level_pct(def.base_level));
        if super::named::of(self.def).is_some() {
            // (Written for the best forged tier's level: before that, as far on as the forge is.)
            s = s.scaled(super::named::forge_pct(self));
        }
        for a in &self.affixes {
            s.add_stat(a.stat, a.value);
        }
        // (A save may hold an item from a time when anything was taken from other players.)
        s.bounded()
    }

    /// Single number for sorting/comparison.
    pub fn power(&self) -> i32 {
        let s = self.stats();
        s.get(Stat::MaxHp)
            + s.get(Stat::Attack) * 4
            + s.get(Stat::Defence) * 3
            + s.get(Stat::Crit) * 2
            + s.get(Stat::MoveSpeed)
            + s.get(Stat::DashCooldown)
    }

    pub fn display_name(&self) -> String {
        if let Some(c) = &self.chart {
            return c.name();
        }
        let name = self.def().map_or("Unknown Item", |d| d.name);
        // Crafted consumables made with a perfect focus hit (or a lucky tree) are "Fine".
        if self.rarity > Rarity::Common
            && self
                .def()
                .is_some_and(|d| matches!(d.kind, ItemKind::Potion(_)))
        {
            return format!("Fine {name}");
        }
        let own_name = super::named::of(self.def).is_some();
        let base = match self.affixes.iter().max_by_key(|a| affix_weight(a)) {
            // (A named piece has its name and no word before it.)
            _ if own_name => name.to_owned(),
            Some(a) => format!("{} {name}", a.stat.affix_word()),
            None => name.to_owned(),
        };
        if self.upgrades > 0 {
            format!("{base} +{}", self.upgrades)
        } else {
            base
        }
    }

    /// Name with a stack count, e.g. `Red Tonic x3`.
    pub fn label(&self) -> String {
        if self.count > 1 {
            format!("{} x{}", self.display_name(), self.count)
        } else {
            self.display_name()
        }
    }

    /// The label with the rarity in words, for places that show it by the text's colour alone:
    /// `Moss Blade (Rare)`. Common things need no word.
    pub fn label_in_words(&self) -> String {
        in_words(self.label(), self.rarity)
    }

    /// The same with one letter, for narrow rows: `Moss Blade (R)`.
    pub fn label_with_letter(&self) -> String {
        match rarity_name(self.rarity).chars().next() {
            Some(c) if self.rarity > Rarity::Common => format!("{} ({c})", self.label()),
            _ => self.label(),
        }
    }

    /// 2-4 letter tag for a slot without an icon.
    pub fn short_tag(&self) -> &'static str {
        let Some(def) = self.def() else {
            return "?";
        };
        match def.kind {
            ItemKind::Equip { class: Some(c), .. } => match c {
                ShortBlade => "SWD",
                LongBlade => "LSW",
                Hammer => "HAM",
                Spear => "SPR",
                Dagger => "DAG",
                Axe => "AXE",
                Staff => "STF",
                Scythe => "SCY",
                Bow => "BOW",
                Arbalest => "ARB",
                Sling => "SLG",
                Wisplamp => "LMP",
                Spindle => "SPN",
                Censer => "CEN",
            },
            ItemKind::Equip { slot, .. } => equip_slot_tag(slot),
            ItemKind::Potion(PotionEffect::Heal(_)) => "POT",
            ItemKind::Potion(_) => "ELX",
            ItemKind::Material => "MAT",
            ItemKind::Relic(_) => "REL",
            ItemKind::Lorestone(_) => "LORE",
            ItemKind::Unlock(_) => "MOV",
            ItemKind::Chart => "MAP",
        }
    }
}

fn affix_weight(a: &Affix) -> i32 {
    // Rough value per point, so "+12 HP" doesn't always beat "+3 Attack".
    let per = match a.stat {
        Stat::MaxHp => 1,
        Stat::Attack => 4,
        Stat::Defence => 3,
        Stat::Crit => 2,
        Stat::MoveSpeed | Stat::DashCooldown => 1,
    };
    a.value.saturating_mul(per)
}

pub const fn equip_slot_tag(slot: EquipSlot) -> &'static str {
    match slot {
        EquipSlot::Weapon => "WPN",
        EquipSlot::Head => "HAT",
        EquipSlot::Body => "TOP",
        EquipSlot::Legs => "LEG",
        EquipSlot::Back => "CPE",
        EquipSlot::Trinket => "TRK",
    }
}

pub const fn equip_slot_name(slot: EquipSlot) -> &'static str {
    match slot {
        EquipSlot::Weapon => "Weapon",
        EquipSlot::Head => "Head",
        EquipSlot::Body => "Top",
        EquipSlot::Legs => "Bottom",
        EquipSlot::Back => "Cape",
        EquipSlot::Trinket => "Trinket",
    }
}

/// Colour role of a tooltip line; the UI theme maps it to a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Title(Rarity),
    Normal,
    Dim,
    Good,
    Bad,
}

/// `name (Rare)`; common things need no word.
pub fn in_words(name: String, r: Rarity) -> String {
    if r > Rarity::Common {
        format!("{name} ({})", rarity_name(r))
    } else {
        name
    }
}

/// Tooltip text for `item`: name, type, requirement, stats, and a comparison against `equipped`
/// (the item currently worn in the same slot, if any).
pub fn tooltip(item: &Item, equipped: Option<&Item>, combat_level: u16) -> Vec<(String, Tone)> {
    tooltip_with(item, equipped, combat_level, None)
}

/// [`tooltip`] for somebody who wears these named pieces: how far each set is.
pub fn tooltip_with(
    item: &Item,
    equipped: Option<&Item>,
    combat_level: u16,
    worn: Option<&super::named::Worn>,
) -> Vec<(String, Tone)> {
    let mut out = Vec::new();
    let Some(def) = item.def() else {
        out.push(("Unknown item".to_owned(), Tone::Bad));
        return out;
    };
    out.push((item.label(), Tone::Title(item.rarity)));
    match def.kind {
        ItemKind::Equip { slot, class } => {
            let kind = match class {
                Some(c) => format!("{} {} - {}", rarity_name(item.rarity), c.name(), "weapon"),
                None => format!("{} {}", rarity_name(item.rarity), equip_slot_name(slot)),
            };
            out.push((format!("{kind}  (ilvl {})", item.ilvl), Tone::Dim));
            if let Some(c) = class {
                let p = c.params();
                let far =
                    super::ranged_build::describe(c).or_else(|| super::magic_build::describe(c));
                if let Some(lines) = far {
                    out.extend(lines.map(|l| (l, Tone::Dim)));
                } else {
                    out.push((
                        format!(
                            "Dmg {}%  Reach {:.0}%  Swing {:.2}s  Knock {:.0}%",
                            p.damage_pct,
                            p.reach * 100.0,
                            p.cooldown,
                            p.knockback * 100.0
                        ),
                        Tone::Dim,
                    ));
                }
            }
            let req_tone = if combat_level >= def.level_req {
                Tone::Dim
            } else {
                Tone::Bad
            };
            out.push((format!("Requires Combat level {}", def.level_req), req_tone));
            let mine = item.stats();
            for (s, v) in mine.nonzero() {
                out.push((s.format_mod(v), Tone::Normal));
            }
            if let Some(line) = super::mini_gear::twist_line(item.def) {
                out.push((line, Tone::Good));
            }
            for (line, on) in super::named::lines(item.def, worn) {
                out.push((line, if on { Tone::Good } else { Tone::Dim }));
            }
            if let Some(eq) = equipped {
                let theirs = eq.stats();
                let mut lines = Vec::new();
                for s in Stat::ALL {
                    let d = mine.get(s) - theirs.get(s);
                    if d != 0 {
                        let good = d > 0;
                        // (In words too: less of some stats is better, so the sign says nothing.)
                        let word = if good { "better" } else { "worse" };
                        lines.push((format!("  {} ({word})", s.format_mod(d)), good));
                    }
                }
                out.push((format!("vs. {}:", eq.display_name()), Tone::Dim));
                if lines.is_empty() {
                    out.push(("  no stat difference".to_owned(), Tone::Dim));
                }
                for (t, good) in lines {
                    out.push((t, if good { Tone::Good } else { Tone::Bad }));
                }
                // (Attack alone says little between classes: each deals its own share of it.)
                let share = |c: Option<WeaponClass>| c.map(|c| c.params().damage_pct);
                if let (Some(new), Some(old)) = (
                    share(class),
                    share(eq.def().and_then(ItemDef::weapon_class)),
                ) && new != old
                {
                    let t = format!("  Dmg per hit {new}% of Attack (now {old}%)");
                    out.push((t, Tone::Normal));
                }
            }
        }
        ItemKind::Potion(PotionEffect::Prof(id)) => {
            out.extend(super::prof::data::consumable_tooltip(
                id,
                item.rarity > Rarity::Common,
            ));
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Potion(_) => {
            out.push(("Consumable".to_owned(), Tone::Dim));
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Material => {
            out.push(("Material".to_owned(), Tone::Dim));
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Relic(n) => {
            out.push((format!("{} relic", rarity_name(item.rarity)), Tone::Dim));
            if let Some(r) = super::kit::kit().relic_by_num(n) {
                let req_tone = if combat_level >= r.min_level {
                    Tone::Dim
                } else {
                    Tone::Bad
                };
                out.push((format!("Requires Combat level {}", r.min_level), req_tone));
                for line in super::kit::relic::describe(r) {
                    out.push((line, Tone::Good));
                }
                let stack = match r.stack {
                    super::kit::data::StackRule::Unique => "Only one can be worn".to_owned(),
                    super::kit::data::StackRule::Add => {
                        format!("Copies stack (up to {})", r.max_copies)
                    }
                    super::kit::data::StackRule::Diminish => {
                        format!("Copies stack, halving (up to {})", r.max_copies)
                    }
                };
                out.push((stack, Tone::Dim));
                for x in &r.excludes {
                    if let Some(o) = super::kit::kit().relic_by_id(x) {
                        out.push((format!("Not with {}", o.name), Tone::Bad));
                    }
                }
            }
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Lorestone(n) => {
            out.push(("Lorestone - use to learn".to_owned(), Tone::Dim));
            if let Some(a) = super::kit::kit().ability_by_num(n) {
                out.push((
                    format!(
                        "{}: {:.0} kindle, {:.1}s cooldown",
                        a.name, a.cost, a.cooldown
                    ),
                    Tone::Good,
                ));
            }
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Unlock(_) => {
            out.push(("Movement unlock - use to learn".to_owned(), Tone::Dim));
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
        ItemKind::Chart => {
            let what = match &item.chart {
                Some(_) => "Treasure chart - use to unfold it".to_owned(),
                None => format!(
                    "{} of these make a whole chart - use to piece one together",
                    super::charts::SCRAPS
                ),
            };
            out.push((what, Tone::Dim));
            out.push((def.blurb.to_owned(), Tone::Normal));
        }
    }
    if matches!(def.kind, ItemKind::Equip { .. }) && !def.blurb.is_empty() {
        out.push((def.blurb.to_owned(), Tone::Dim));
    }
    out
}

/// Base affix size per stat at item level 1.
const fn affix_base(stat: Stat) -> i32 {
    match stat {
        Stat::MaxHp => 4,
        Stat::Attack => 1,
        Stat::Defence => 1,
        Stat::MoveSpeed => 3,
        Stat::Crit => 2,
        Stat::DashCooldown => 4,
    }
}

const fn affix_strength_pct(r: Rarity) -> i32 {
    match r {
        Rarity::Common => 0,
        Rarity::Uncommon => 100,
        Rarity::Rare => 130,
        Rarity::Epic => 170,
        Rarity::Legendary => 200,
    }
}

/// The largest value any affix of `stat` is rolled with at `ilvl` (see [`roll_affixes`]).
pub fn affix_top(stat: Stat, ilvl: u16) -> i32 {
    let level_scale = 100 + 25 * i32::from(ilvl.saturating_sub(1));
    (affix_base(stat) * level_scale / 100 * affix_strength_pct(Rarity::Legendary) / 100).max(1)
}

/// Rolls affixes for an item of `rarity` at `ilvl`. `roll(n)` must return a value in `0..n`.
pub fn roll_affixes(rarity: Rarity, ilvl: u16, mut roll: impl FnMut(u32) -> u32) -> Vec<Affix> {
    let mut pool: Vec<Stat> = Stat::ALL.to_vec();
    let mut out = Vec::new();
    for _ in 0..affix_count(rarity) {
        if pool.is_empty() {
            break;
        }
        let stat = pool.remove(roll(pool.len() as u32) as usize);
        let level_scale = 100 + 25 * i32::from(ilvl.saturating_sub(1));
        let quality = 70 + roll(31) as i32; // 70..=100 %
        let v =
            affix_base(stat) * level_scale / 100 * affix_strength_pct(rarity) / 100 * quality / 100;
        out.push(Affix {
            stat,
            value: v.max(1),
        });
    }
    out
}

/// Rolls one replacement affix whose stat is not in `exclude` (forge reroll). Same value
/// formula as [`roll_affixes`]. `None` if every stat is excluded or the rarity has no affixes.
pub fn roll_affix_excluding(
    rarity: Rarity,
    ilvl: u16,
    exclude: &[Stat],
    mut roll: impl FnMut(u32) -> u32,
) -> Option<Affix> {
    if affix_count(rarity) == 0 {
        return None;
    }
    let pool: Vec<Stat> = Stat::ALL
        .into_iter()
        .filter(|s| !exclude.contains(s))
        .collect();
    if pool.is_empty() {
        return None;
    }
    let stat = pool[roll(pool.len() as u32) as usize];
    let level_scale = 100 + 25 * i32::from(ilvl.saturating_sub(1));
    let quality = 70 + roll(31) as i32;
    let v = affix_base(stat) * level_scale / 100 * affix_strength_pct(rarity) / 100 * quality / 100;
    Some(Affix {
        stat,
        value: v.max(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_unique_and_schemed() {
        let mut ids: Vec<_> = ITEM_DB.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ITEM_DB.len());
        for d in ITEM_DB {
            if let Some((slot, v)) = d.visual {
                assert!(is_gear_look(slot, v), "{}", d.name);
                let base = match d.id {
                    // Training weapons are 110 + v (a second item per weapon look).
                    112..=118 => d.id - 10,
                    // Ranged weapons: 131-133 show looks 33-35, so do their training versions.
                    131..=133 => d.id + 2,
                    134..=136 => d.id - 1,
                    // Focuses: 141-143 and 144-146 show 57-59.
                    141..=143 => d.id + 16,
                    144..=146 => d.id + 13,
                    id => id,
                };
                if matches!(slot, Slot::Weapon) {
                    assert_eq!(base % 100, v, "{}", d.name);
                }
                assert_eq!(
                    d.is_starter(),
                    matches!(d.id, 112..=118 | 134..=136 | 144..=146),
                    "{}",
                    d.name
                );
                if let Some(c) = d.weapon_class() {
                    let look = super::super::cosmetic_catalog::weapon_variant_class(v);
                    assert_eq!(look, Some(c), "{}: a look of its class", d.name);
                }
            }
        }
    }

    /// A Riveted Helm was drawn as a green hood, the Bastion Plate as a ragged shirt.
    #[test]
    fn gear_looks_like_its_name() {
        let drawn: &[(&str, &[&str])] = &[
            ("Breeches", &["Trousers"]),
            ("Cap", &["Cap"]),
            ("Cape", &["Cape"]),
            ("Circlet", &["Circlet"]),
            ("Coat", &["Coat"]),
            ("Gambeson", &["Jacket"]),
            ("Goggles", &["Goggles"]),
            ("Greaves", &["Greaves"]),
            ("Hat", &["Hat"]),
            ("Headband", &["Headband"]),
            ("Helm", &["Helm"]),
            ("Hood", &["Hood"]),
            ("Jerkin", &["Ragged Shirt"]),
            ("Kilt", &["Kilt"]),
            ("Mantle", &["Mantle", "Tattered Cloak"]),
            ("Plate", &["Plate"]),
            ("Robe", &["Robe"]),
            ("Scarf", &["Scarf"]),
            ("Shirt", &["Tunic", "Mail"]),
            ("Shroud", &["Mantle"]),
            ("Skirt", &["Skirt"]),
            ("Slacks", &["Pants"]),
            ("Tabard", &["Poncho"]),
            ("Tights", &["Leggings"]),
            ("Trousers", &["Trousers"]),
            ("Vest", &["Vest"]),
            ("Visor", &["Great Helm"]),
            ("Waders", &["Tall Boots"]),
            ("Wrap", &["Wrap"]),
            ("Wreath", &["Leaf Crown"]),
        ];
        let cat = super::super::cosmetic_catalog::catalog();
        for d in ITEM_DB {
            let Some((slot, v)) = d.visual.filter(|(s, _)| *s != Slot::Weapon) else {
                continue;
            };
            let noun = d.name.rsplit(' ').next().unwrap();
            let art = &cat.item(slot, v).unwrap().name;
            let fits = drawn.iter().find(|(n, _)| *n == noun);
            let (_, fits) = fits.unwrap_or_else(|| panic!("{}: what is it drawn as?", d.name));
            assert!(
                fits.iter().any(|f| art.contains(f)),
                "{} is drawn as {art}",
                d.name
            );
        }
    }

    #[test]
    fn every_art_variant_has_an_item() {
        for slot in [
            Slot::Headgear,
            Slot::Top,
            Slot::Bottom,
            Slot::Cape,
            Slot::Weapon,
        ] {
            for v in (1..=100).filter(|v| is_gear_look(slot, *v)) {
                let d = def_for_part(slot, v).unwrap_or_else(|| panic!("{slot:?} {v}"));
                if ranged_gear_looks()
                    .chain(magic_gear_looks())
                    .any(|r| r == v)
                {
                    let look = super::super::cosmetic_catalog::weapon_variant_class(v);
                    assert_eq!(d.weapon_class(), look, "{}", d.name);
                }
            }
        }
        // Tier I looks cover every class exactly once.
        let classes: Vec<_> = (1..=8)
            .chain(33..=35)
            .chain(57..=59)
            .filter_map(|v| def_for_part(Slot::Weapon, v).and_then(ItemDef::weapon_class))
            .collect();
        for c in WeaponClass::ALL {
            assert_eq!(classes.iter().filter(|x| **x == c).count(), 1, "{c:?}");
        }
        assert_eq!(part_variants(Slot::Hair), 10);
        assert_eq!(part_variants(Slot::Face), 8);
    }

    #[test]
    fn rarity_and_level_scale_stats() {
        let mut a = Item::new(104, 1);
        let base = a.stats().get(Stat::Attack);
        a.rarity = Rarity::Epic;
        a.ilvl = 6;
        assert!(a.stats().get(Stat::Attack) > base);
        a.affixes.push(Affix {
            stat: Stat::Crit,
            value: 4,
        });
        assert_eq!(a.stats().get(Stat::Crit), 4);
        assert_eq!(a.display_name(), "Keen Reedline Pike");
    }

    #[test]
    fn affixes_follow_rarity() {
        let mut n = 0u32;
        let mut roll = |m: u32| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (n >> 8) % m
        };
        assert!(roll_affixes(Rarity::Common, 5, &mut roll).is_empty());
        assert_eq!(roll_affixes(Rarity::Uncommon, 5, &mut roll).len(), 1);
        let epic = roll_affixes(Rarity::Epic, 5, &mut roll);
        assert_eq!(epic.len(), 3);
        // Distinct stats.
        assert!(epic[0].stat != epic[1].stat && epic[1].stat != epic[2].stat);
        assert!(epic.iter().all(|a| a.value >= 1));
        // Higher level => bigger rolls (on average; compare max quality).
        let lo = roll_affixes(Rarity::Rare, 1, |m| m - 1);
        let hi = roll_affixes(Rarity::Rare, 12, |m| m - 1);
        assert!(hi[0].value > lo[0].value);
    }

    #[test]
    fn stacking_rules() {
        let a = Item::new(RED_TONIC, 2);
        assert!(a.stacks_with(&Item::new(RED_TONIC, 1)));
        assert!(!a.stacks_with(&Item::new(HEARTY_DRAUGHT, 1)));
        assert!(!Item::new(101, 1).stacks_with(&Item::new(101, 1)));
        assert_eq!(a.label(), "Red Tonic x2");
    }

    #[test]
    fn tooltip_compares() {
        let mut new = Item::new(102, 1);
        new.rarity = Rarity::Rare;
        let old = Item::new(101, 1);
        let lines = tooltip(&new, Some(&old), 1);
        assert!(matches!(lines[0].1, Tone::Title(Rarity::Rare)));
        assert!(
            lines
                .iter()
                .any(|(t, tone)| t.contains("Attack") && *tone == Tone::Good)
        );
        assert!(
            lines
                .iter()
                .any(|(t, tone)| t.contains("Requires Combat level 3") && *tone == Tone::Bad)
        );
        // Ranged weapons show a quiver, not a reach.
        let bow = tooltip(&Item::new(131, 1), Some(&old), 5);
        assert!(bow.iter().any(|(t, _)| t.contains("Quiver 5")));
        assert!(bow.iter().any(|(t, _)| t.contains("after a dash")));
        assert!(
            !bow.iter()
                .any(|(t, _)| t.contains("Reach") || t.contains("Swing"))
        );
        assert!(!lines.iter().any(|(t, _)| t.contains("Quiver")));
        // Focuses show what a cast costs in glow and what their special is called.
        for (id, words) in [
            (141, ["Glow 20/s", "Wispburst"]),
            (142, ["Knots 4", "Drawtight"]),
            (143, ["Smoulders 3", "Flare-up"]),
        ] {
            let t = tooltip(&Item::new(id, 1), Some(&old), 5);
            for w in words {
                assert!(t.iter().any(|(l, _)| l.contains(w)), "{id}: {w} in {t:?}");
            }
            assert!(
                !t.iter().any(|(l, _)| l.contains("Reach")
                    || l.contains("Swing")
                    || l.contains("Quiver"))
            );
        }
        let share = |t: &[(String, Tone)]| t.iter().any(|(l, _)| l.contains("Dmg per hit"));
        assert!(share(&bow), "{bow:?}");
        let same = tooltip(&old, Some(&old), 1);
        assert!(!share(&same), "{same:?}");
        let pot = tooltip(&Item::new(RED_TONIC, 3), None, 1);
        assert!(pot.iter().any(|(t, _)| t.contains("35%")));
    }
}
