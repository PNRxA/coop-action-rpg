//! Gear that only a mini-boss leaves behind (docs/MINIBOSSES.md): ids 1601-1619, no recipe, not sold,
//! always Epic at the zone's item level. The tables are written for item level 1, like all looted
//! gear, and stay a little under what the forge makes for the same level; on top each has one small effect of its
//! own (its twist, about half of what a relic does) while it is worn.

use coop_protocol::{EquipSlot, Rarity, Slot};

use super::items::{DefId, Item, ItemDef, ItemKind, roll_affixes};
use super::kit::data::EffectKind;
use super::kit::relic::{Bonuses, describe_effect};
use super::loot::Rng;
use super::stats::Stat::{
    self, Attack as ATK, Crit as CRIT, DashCooldown as DASH, Defence as DEF, MaxHp as HP,
    MoveSpeed as SPD,
};
use super::stats::WeaponClass::{self, Arbalest, Dagger, Hammer, Spear, Staff};

pub struct MiniGear {
    pub def: ItemDef,
    /// The mini-boss that has it (its icon is `gear_mini_<key>`).
    pub icon: &'static str,
    pub twist: (EffectKind, i32),
}

type Table = &'static [(Stat, i32)];

#[allow(clippy::too_many_arguments)]
const fn piece(
    n: u16,
    icon: &'static str,
    name: &'static str,
    slot: EquipSlot,
    class: Option<WeaponClass>,
    req: u16,
    look: (Slot, u16),
    base: Table,
    twist: (EffectKind, i32),
    blurb: &'static str,
) -> MiniGear {
    MiniGear {
        def: ItemDef {
            id: 1600 + n,
            name,
            kind: ItemKind::Equip { slot, class },
            level_req: req,
            base,
            base_level: 1,
            visual: Some(look),
            max_stack: 1,
            blurb,
        },
        icon,
        twist,
    }
}

use EquipSlot::{Back, Body, Head, Legs, Weapon};

/// Append only; never reuse an id.
pub static MINI_GEAR: [MiniGear; 19] = [
    piece(
        1,
        "gear_mini_tangle",
        "Tangleroot Switch",
        Weapon,
        Some(Staff),
        5,
        (Slot::Weapon, 7),
        &[(ATK, 5), (HP, 6)],
        (EffectKind::RegenPct, 1),
        "Cut from Mother Tangle. It puts out a leaf when nobody is hitting anything with it.",
    ),
    piece(
        2,
        "gear_mini_siphon",
        "Siphon Waders",
        Legs,
        None,
        10,
        (Slot::Bottom, 5),
        &[(HP, 8), (DEF, 2)],
        (EffectKind::MagnetPct, 40),
        "They still draw. Small things come up to you and seem surprised.",
    ),
    piece(
        3,
        "gear_mini_eavesdrop",
        "Eavesdropper's Hood",
        Head,
        None,
        11,
        (Slot::Headgear, 6),
        &[(CRIT, 4), (HP, 8), (DEF, 1)],
        (EffectKind::IframesPct, 20),
        "All ears. You hear the second blow coming while the first is still ringing.",
    ),
    piece(
        4,
        "gear_mini_sevenfold",
        "Seventh Face",
        Weapon,
        Some(Dagger),
        18,
        (Slot::Weapon, 5),
        &[(ATK, 3), (CRIT, 4)],
        (EffectKind::KillHaste, 10),
        "The other six are looking for it.",
    ),
    piece(
        5,
        "gear_mini_clutchstone",
        "Geode Coat",
        Body,
        None,
        24,
        (Slot::Top, 8),
        &[(HP, 12), (DEF, 3)],
        (EffectKind::ThornsPct, 60),
        "Plain outside. It took ten good blows to find out about the inside.",
    ),
    piece(
        6,
        "gear_mini_grist",
        "Foreman's Shovel",
        Weapon,
        Some(Hammer),
        32,
        (Slot::Weapon, 3),
        &[(ATK, 7), (DEF, 1)],
        (EffectKind::MaterialFindPct, 10),
        "Grist never leaned on it once. It turns up things worth keeping.",
    ),
    piece(
        7,
        "gear_mini_wheeze",
        "Bellows Cloak",
        Back,
        None,
        36,
        (Slot::Cape, 3),
        &[(DASH, 8), (HP, 5)],
        (EffectKind::DashHaste, 7),
        "It breathes in when you stop and out when you go.",
    ),
    piece(
        8,
        "gear_mini_gantry",
        "Gantry Hook",
        Weapon,
        Some(Arbalest),
        38,
        (Slot::Weapon, 34),
        &[(ATK, 9)],
        (EffectKind::KnockbackPct, 18),
        "Rated for two tons. What it lets go of stays let go.",
    ),
    piece(
        9,
        "gear_mini_kiteabbot",
        "Abbot's Kite",
        Back,
        None,
        44,
        (Slot::Cape, 5),
        &[(DASH, 9), (SPD, 6)],
        (EffectKind::AirborneDamagePct, 10),
        "The string is cut. It doesn't know that yet, so mind the edges of things.",
    ),
    piece(
        10,
        "gear_mini_cantor",
        "Ninth Chime",
        Weapon,
        Some(Staff),
        46,
        (Slot::Weapon, 7),
        &[(ATK, 5), (HP, 6)],
        (EffectKind::CooldownPct, 8),
        "Eight others are in tune. Everything comes round a little sooner with this one.",
    ),
    piece(
        11,
        "gear_mini_saintnobody",
        "Nobody's Halo",
        Head,
        None,
        49,
        (Slot::Headgear, 10),
        &[(CRIT, 5), (ATK, 2), (HP, 7)],
        (EffectKind::MaxKindle, 15),
        "Awarded for services to nobody. It holds a light well.",
    ),
    piece(
        12,
        "gear_mini_saltwidow",
        "Widow's Veil",
        Head,
        None,
        50,
        (Slot::Headgear, 6),
        &[(DEF, 6), (HP, 10)],
        (EffectKind::PeriodicShield, 32),
        "Salt sets over it, and over you, if you stand still in your grief long enough.",
    ),
    piece(
        13,
        "gear_mini_sluicejaw",
        "Sluice Plate",
        Body,
        None,
        50,
        (Slot::Top, 10),
        &[(HP, 18), (DEF, 6), (SPD, -4)],
        (EffectKind::WaterDamagePct, 18),
        "Opens at low water, shuts at high. In between you'll want to be up to the chest.",
    ),
    piece(
        14,
        "gear_mini_divernought",
        "Lead Boots",
        Legs,
        None,
        50,
        (Slot::Bottom, 7),
        &[(DEF, 5), (HP, 8), (SPD, -1)],
        (EffectKind::WeightWardPct, 35),
        "Nothing makes you heavy that hasn't met these first.",
    ),
    piece(
        15,
        "gear_mini_stairwright",
        "Riser",
        Weapon,
        Some(Hammer),
        50,
        (Slot::Weapon, 3),
        &[(ATK, 7), (DEF, 1)],
        (EffectKind::PogoDamagePct, 20),
        "One step, not yet laid. It is always just about to be under you.",
    ),
    piece(
        16,
        "gear_mini_linewalker",
        "Balancing Pole",
        Weapon,
        Some(Spear),
        50,
        (Slot::Weapon, 4),
        &[(ATK, 5)],
        (EffectKind::AirborneKindle, 4),
        "Hold it in the middle. If it dips to one side, you are thinking about falling.",
    ),
    piece(
        17,
        "gear_mini_wingchair",
        "Antimacassar",
        Back,
        None,
        50,
        (Slot::Cape, 3),
        &[(DASH, 8), (HP, 7)],
        (EffectKind::IframesPct, 20),
        "It kept heads off the good chair. Now it keeps the good chair off you.",
    ),
    piece(
        18,
        "gear_mini_tallboy",
        "Sunday Best",
        Body,
        None,
        50,
        (Slot::Top, 8),
        &[(HP, 16), (DEF, 5)],
        (EffectKind::CoinPct, 15),
        "From the bottom drawer, where it was being kept for something.",
    ),
    piece(
        19,
        "gear_mini_halfpast",
        "Minute Hand",
        Weapon,
        Some(Spear),
        50,
        (Slot::Weapon, 4),
        &[(ATK, 5)],
        (EffectKind::SwingSpeedPct, 6),
        "The hour hand is still in use.",
    ),
];

pub fn of(id: DefId) -> Option<&'static MiniGear> {
    MINI_GEAR.iter().find(|g| g.def.id == id)
}

/// The tooltip's line for a piece's twist.
pub fn twist_line(id: DefId) -> Option<String> {
    of(id).map(|g| format!("Twist: {}", describe_effect(g.twist.0, g.twist.1, None)))
}

/// What the twists of the worn pieces come to (each counts once: one piece a slot).
pub fn twists<'a>(worn: impl Iterator<Item = &'a Item>) -> Bonuses {
    let mut b = Bonuses::default();
    for g in worn.filter_map(|i| of(i.def)) {
        b.add(g.twist.0, g.twist.1, None);
    }
    b.clamp()
}

/// A fresh one as its mini-boss leaves it in a zone of `level`.
pub fn dropped(id: DefId, level: u16, rng: &mut Rng) -> Option<Item> {
    let g = of(id)?;
    let ilvl = g.def.made_at(level);
    let mut it = Item::new(id, 1);
    it.rarity = Rarity::Epic;
    it.ilvl = ilvl;
    it.affixes = roll_affixes(it.rarity, ilvl, |n| rng.below(n));
    Some(it)
}

#[cfg(test)]
mod tests {
    use super::super::balance_model::{FORGED_SETS, LOOT_SET, forged_for};
    use super::super::character::Character;
    use super::super::items::{icon_hint, item_def, level_pct, rarity_base_pct, tooltip};
    use super::*;

    /// Stats of a table per 100 % of the level curve, roughly weighed against each other.
    fn worth(id: DefId) -> f64 {
        let d = item_def(id).unwrap();
        let v: i32 = d
            .base
            .iter()
            .map(|(s, v)| {
                v * match s {
                    ATK => 5,
                    DEF => 3,
                    CRIT => 2,
                    HP => 1,
                    _ => 1,
                }
            })
            .sum();
        f64::from(v) * 100.0 / f64::from(level_pct(d.base_level))
    }

    #[test]
    fn a_piece_keeps_up_with_loot_and_stays_under_the_forged_one() {
        for g in &MINI_GEAR {
            let d = &g.def;
            let (loot, forged) = match d.kind {
                ItemKind::Equip { class: Some(c), .. } => (LOOT_SET.weapon_of(c), {
                    let set = forged_for(d.level_req).unwrap_or(&FORGED_SETS[0]);
                    set.weapon_of(c)
                }),
                ItemKind::Equip { slot, .. } => {
                    let set = forged_for(d.level_req).unwrap_or(&FORGED_SETS[0]);
                    match slot {
                        Head => (LOOT_SET.head, set.head),
                        Body => (LOOT_SET.body, set.body),
                        Legs => (LOOT_SET.legs, set.legs),
                        _ => (LOOT_SET.back.unwrap(), set.back.unwrap()),
                    }
                }
                _ => panic!("{} is not gear", d.name),
            };
            let (own, loot, forged) = (worth(d.id), worth(loot), worth(forged));
            let than = own / loot;
            assert!((0.5..=1.35).contains(&than), "{}: x{than:.2}", d.name);
            // Epic against the Rare one that the forge makes.
            let epic = f64::from(rarity_base_pct(Rarity::Epic));
            let rare = f64::from(rarity_base_pct(Rarity::Rare));
            assert!(
                own * epic < forged * rare * 1.02,
                "{}: {:.1} against {:.1}",
                d.name,
                own * epic,
                forged * rare
            );
        }
    }

    #[test]
    fn a_twist_works_while_worn_and_is_told() {
        for g in &MINI_GEAR {
            let it = dropped(g.def.id, 40, &mut Rng::new(3)).unwrap();
            assert_eq!(it.rarity, Rarity::Epic, "{}", g.def.name);
            assert!(it.ilvl >= 40 && it.is_valid());
            assert_eq!(icon_hint(it.def), Some(g.icon));
            let line = twist_line(it.def).unwrap();
            assert!(line.len() > "Twist: ".len(), "{}", g.def.name);
            assert!(tooltip(&it, None, 50).iter().any(|(t, _)| *t == line));
            let mut c = Character::new("T");
            let bare = c.bonuses();
            let slot = it.def().unwrap().equip_slot().unwrap();
            c.equipment.insert(slot, it);
            assert_ne!(c.bonuses(), bare, "{} does nothing", g.def.name);
            c.equipment.remove(&slot);
            assert_eq!(c.bonuses(), bare);
        }
    }
}
