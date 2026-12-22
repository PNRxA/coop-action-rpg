//! Turning bought tree nodes into numbers: every node effect goes through the shared effect
//! vocabulary ([`EffectKind`], the same one relics use) into one [`Bonuses`] aggregate, which
//! the stats, combat profile, kit, loot, shop and forge code read. Plus the text and icon of
//! an effect for the UI.

use super::data::{NodeDef, SkillDef, skills};
use super::progress::SkillSave;
use crate::logic::kit::data::{EffectKind, RelicEffect, kit};
use crate::logic::kit::relic::Bonuses;
use crate::logic::stats::{Stat, WeaponClass};

/// Whether a skill's tree applies: weapon trees only while that class is wielded.
pub fn tree_applies(def: &SkillDef, wielded: Option<WeaponClass>) -> bool {
    def.class.is_none() || def.class == wielded
}

/// Adds one effect at `ranks` ranks of the node of skill `skill`.
pub fn add_effect(b: &mut Bonuses, e: &RelicEffect, ranks: u8, skill: &str) {
    let v = e.value * i32::from(ranks);
    match e.kind {
        EffectKind::Ability => {
            if let Some(a) = &e.ability
                && !b.abilities.contains(a)
            {
                b.abilities.push(a.clone());
            }
        }
        EffectKind::SkillXpPct => {
            *b.skill_xp_pct.entry(skill.to_owned()).or_default() += v;
        }
        k if crate::logic::prof::bonus::ProfBonus::handles(k) => {
            b.prof.entry(skill.to_owned()).or_default().add(k, v);
        }
        k => b.add(k, v, e.stat),
    }
}

/// Everything the bought nodes of every tree add up to, for a character wielding `wielded`.
pub fn tree_bonuses(save: &SkillSave, wielded: Option<WeaponClass>) -> Bonuses {
    let mut b = Bonuses::default();
    for def in &skills().skills {
        if !tree_applies(def, wielded) {
            continue;
        }
        for (n, r) in save.bought(def) {
            for e in &n.effects {
                add_effect(&mut b, e, r, &def.id);
            }
        }
    }
    b.clamp()
}

/// Player-facing text of one effect at `ranks` ranks (`+6 Max HP`, `Wall jump`...).
pub fn describe(e: &RelicEffect, ranks: u8) -> String {
    let v = e.value * i32::from(ranks.max(1));
    let pct = |what: &str| format!("{v:+}% {what}");
    match e.kind {
        EffectKind::Stat => e.stat.map_or_else(String::new, |s| s.format_mod(v)),
        EffectKind::WallJump => "Wall jump".into(),
        EffectKind::DoubleJump => "Double jump".into(),
        EffectKind::Ability => {
            let a = e.ability.as_deref().unwrap_or("");
            format!(
                "Ability: {}",
                kit().ability(a).map_or(a, |d| d.name.as_str())
            )
        }
        EffectKind::KindleOnHitPct => pct("kindle per hit"),
        EffectKind::AirDashes => format!("{v:+} air dash"),
        EffectKind::FullHpWave => format!("Swings at full HP throw a wave ({v}%)"),
        EffectKind::ThornsPct => format!("Thorns: {v}% of contact damage back"),
        EffectKind::MagnetPct => pct("pickup reach"),
        EffectKind::CoinPct => pct("coins"),
        EffectKind::IframesPct => pct("invulnerability after a hit"),
        EffectKind::CritHealPct => format!("Crits heal {v}% Max HP"),
        EffectKind::AirborneDamagePct => pct("damage in the air"),
        EffectKind::ReviveSpeedPct => pct("revive speed"),
        EffectKind::ReviveHpPct => pct("HP after a revive"),
        EffectKind::OnHitBurn => format!("{v}% chance to burn on hit"),
        EffectKind::OnHitChill => format!("{v}% chance to chill on hit"),
        EffectKind::OnHitPoison => format!("{v}% chance to poison on hit"),
        EffectKind::DashHaste => format!("Haste for {:.1} s after a dash", v as f32 / 10.0),
        EffectKind::CooldownPct => format!("-{v}% ability cooldowns"),
        EffectKind::MaxKindle => format!("{v:+} max kindle"),
        EffectKind::PeriodicShield => format!("A free shell every {} s", e.value),
        EffectKind::LowHpDamagePct => pct("damage below 1/3 HP"),
        EffectKind::PogoDamagePct => pct("pogo damage"),
        EffectKind::PogoKindle => format!("{v:+} kindle per pogo"),
        EffectKind::RegenPct => format!("Regenerate {v}% Max HP/s out of combat"),
        EffectKind::AbilityCostPct => format!("-{v}% ability kindle cost"),
        EffectKind::StatusSecsPct => pct("status duration"),
        EffectKind::CheatDeath => format!("Survive a lethal blow (every {} s)", e.value),
        EffectKind::MendHealPct => pct("Hearthmend healing"),
        EffectKind::WindWardPct => format!("-{v}% push from gusts and great breaths"),
        EffectKind::AirborneKindle => format!("{v:+} kindle per second in the air"),
        EffectKind::WaterDamagePct => pct("damage in deep water"),
        EffectKind::KillHaste => format!("Haste for {:.1} s after a kill", v as f32 / 10.0),
        EffectKind::WeaponDamagePct => pct("weapon damage"),
        EffectKind::ComboExtra => format!("{v:+} swing per combo"),
        EffectKind::ReachPct => pct("reach"),
        EffectKind::SwingSpeedPct => pct("swing speed"),
        EffectKind::KnockbackPct => pct("knockback"),
        EffectKind::SpecialPowerPct => pct("charged special damage"),
        EffectKind::CritDamagePct => pct("crit damage"),
        EffectKind::SprintPct => pct("speed while sprinting"),
        EffectKind::ZoneHastePct => format!(
            "{v:+}% speed for {:.0} s after entering a zone",
            skills().zone_haste_secs
        ),
        EffectKind::AbilityDamagePct => pct("ability damage"),
        EffectKind::MendCostPct => format!("-{v}% Hearthmend cost"),
        EffectKind::MendChannelPct => format!("-{v}% Hearthmend channel time"),
        EffectKind::HealPowerPct => pct("party heal power"),
        EffectKind::PotionHealPct => pct("tonic healing"),
        EffectKind::UpgradeCostPct => format!("-{v}% upgrade coins"),
        EffectKind::RerollCostPct => format!("-{v}% reroll coins"),
        EffectKind::CraftCostPct => format!("-{v}% crafting coins"),
        EffectKind::SalvageBonusPct => pct("salvage yield"),
        EffectKind::MaterialFindPct => format!("{v}% chance of an extra material"),
        EffectKind::GearFindPct => format!("{v:+}% gear find"),
        EffectKind::GemFindPct => pct("gem find"),
        EffectKind::BuyDiscountPct => format!("-{v}% merchant prices"),
        EffectKind::SellBonusPct => pct("sell prices"),
        EffectKind::ShopSlots => format!("{v:+} merchant gear slot"),
        EffectKind::MapReveal => "Map shows undiscovered zones".into(),
        EffectKind::HazardWardPct => format!("-{v}% hazard damage"),
        EffectKind::AuraDamage => format!(
            "Aura: allies near you deal +{}% damage",
            skills().aura.damage_pct
        ),
        EffectKind::AuraDefence => format!(
            "Aura: allies near you take -{}% damage",
            skills().aura.defence_pct
        ),
        EffectKind::AuraRegen => format!(
            "Aura: allies near you heal {}% Max HP/s",
            skills().aura.regen_pct
        ),
        EffectKind::AuraPower => format!("Auras +{}% stronger", skills().aura.power_pct),
        EffectKind::SharedXpPct => pct("XP from allies' kills"),
        EffectKind::SkillXpPct => pct("XP for this skill"),
        k => crate::logic::prof::bonus::describe(k, v).unwrap_or_default(),
    }
}

/// All effect lines of a node at `ranks` ranks.
pub fn describe_node(n: &NodeDef, ranks: u8) -> Vec<String> {
    n.effects.iter().map(|e| describe(e, ranks)).collect()
}

/// Icon atlas key for a node: ability / unlock / status icons where they exist, else a node
/// category icon (`node_<category>`, tools/artgen).
pub fn node_icon(n: &NodeDef) -> String {
    let Some(e) = n.effects.first() else {
        return "node_xp".into();
    };
    let cat = match e.kind {
        EffectKind::Ability => {
            return format!("ability_{}", e.ability.as_deref().unwrap_or(""));
        }
        EffectKind::WallJump => return "unlock_wall_jump".into(),
        EffectKind::DoubleJump => return "unlock_double_jump".into(),
        EffectKind::OnHitPoison => return "status_poison".into(),
        EffectKind::OnHitBurn => return "status_burn".into(),
        EffectKind::OnHitChill => return "status_chill".into(),
        EffectKind::DashHaste => return "status_haste".into(),
        EffectKind::PeriodicShield => return "status_shielded".into(),
        EffectKind::Stat => match e.stat {
            Some(Stat::Attack) => "attack",
            Some(Stat::MaxHp) => "hp",
            Some(Stat::Defence) => "defence",
            Some(Stat::MoveSpeed) => "speed",
            Some(Stat::Crit) => "crit",
            Some(Stat::DashCooldown) | None => "dash",
        },
        EffectKind::WeaponDamagePct | EffectKind::LowHpDamagePct => "attack",
        EffectKind::CritDamagePct | EffectKind::CritHealPct => "crit",
        EffectKind::ComboExtra | EffectKind::SwingSpeedPct => "combo",
        EffectKind::ReachPct | EffectKind::KnockbackPct => "reach",
        EffectKind::SpecialPowerPct | EffectKind::FullHpWave => "special",
        EffectKind::SprintPct | EffectKind::ZoneHastePct => "speed",
        EffectKind::AirDashes | EffectKind::IframesPct => "dash",
        EffectKind::RegenPct | EffectKind::CheatDeath => "hp",
        EffectKind::ThornsPct | EffectKind::HazardWardPct => "defence",
        EffectKind::KindleOnHitPct
        | EffectKind::MaxKindle
        | EffectKind::PogoKindle
        | EffectKind::AbilityCostPct
        | EffectKind::CooldownPct
        | EffectKind::AbilityDamagePct
        | EffectKind::StatusSecsPct => "kindle",
        EffectKind::MendHealPct
        | EffectKind::MendCostPct
        | EffectKind::MendChannelPct
        | EffectKind::HealPowerPct
        | EffectKind::PotionHealPct => "heal",
        EffectKind::ReviveSpeedPct | EffectKind::ReviveHpPct => "revive",
        EffectKind::CoinPct
        | EffectKind::MagnetPct
        | EffectKind::BuyDiscountPct
        | EffectKind::SellBonusPct
        | EffectKind::ShopSlots => "coin",
        EffectKind::MaterialFindPct | EffectKind::GearFindPct | EffectKind::GemFindPct => "find",
        EffectKind::UpgradeCostPct
        | EffectKind::RerollCostPct
        | EffectKind::CraftCostPct
        | EffectKind::SalvageBonusPct => "forge",
        EffectKind::MapReveal => "map",
        EffectKind::AuraDamage
        | EffectKind::AuraDefence
        | EffectKind::AuraRegen
        | EffectKind::AuraPower
        | EffectKind::SharedXpPct => "aura",
        EffectKind::AirborneDamagePct
        | EffectKind::PogoDamagePct
        | EffectKind::WindWardPct
        | EffectKind::AirborneKindle => "air",
        EffectKind::WaterDamagePct => "attack",
        EffectKind::KillHaste => return "status_haste".into(),
        EffectKind::SkillXpPct => "xp",
        EffectKind::YieldPct | EffectKind::RichChancePct => "yield",
        EffectKind::WindowPct => "timing",
        EffectKind::RareFindPct => "find",
        EffectKind::RespawnPct => "regrow",
        EffectKind::QualityPct
        | EffectKind::InputSavePct
        | EffectKind::BuffSecsPct
        | EffectKind::BuffPowerPct => "brew",
    };
    format!("node_{cat}")
}

/// Every node-category icon key (tools/artgen draws one per key).
/// (Keep in step with tools/artgen/skill_art.py `NODES` and verify.py.)
pub const NODE_ICON_CATEGORIES: [&str; 23] = [
    "attack", "hp", "defence", "speed", "crit", "dash", "combo", "reach", "special", "kindle",
    "heal", "revive", "coin", "find", "forge", "map", "aura", "air", "xp", "yield", "timing",
    "regrow", "brew",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn at(level: u16) -> u32 {
        skills().xp_for_level(level)
    }

    #[test]
    fn bought_nodes_become_bonuses() {
        let mut s = SkillSave::default();
        s.add_xp("barkhide", at(10));
        s.buy("barkhide", "thick_skin").unwrap();
        s.buy("barkhide", "thick_skin").unwrap();
        let b = tree_bonuses(&s, None);
        assert_eq!(b.stats.get(Stat::MaxHp), 12);
        s.buy("barkhide", "hardy").unwrap();
        s.buy("barkhide", "thornhide").unwrap();
        let b = tree_bonuses(&s, None);
        assert_eq!(b.stats.get(Stat::MaxHp), 18);
        assert_eq!(b.thorns_pct, 40);
    }

    #[test]
    fn weapon_trees_apply_only_when_wielded() {
        let mut s = SkillSave::default();
        s.add_xp("stonebreak", at(12));
        s.buy("stonebreak", "stonebreak_grip").unwrap();
        s.buy("stonebreak", "stonebreak_edge").unwrap();
        s.buy("stonebreak", "stonebreak_eye").unwrap();
        s.buy("stonebreak", "stonebreak_combo").unwrap();
        let hammer = tree_bonuses(&s, Some(WeaponClass::Hammer));
        assert_eq!(hammer.stats.get(Stat::Attack), 2);
        assert_eq!(hammer.weapon_damage_pct, 4);
        assert_eq!(hammer.combo_extra, 1);
        let dagger = tree_bonuses(&s, Some(WeaponClass::Dagger));
        assert_eq!(dagger, Bonuses::default());
        assert_eq!(tree_bonuses(&s, None), Bonuses::default());
    }

    #[test]
    fn unlocks_abilities_and_xp_bonus() {
        let mut s = SkillSave::default();
        s.add_xp("vaulting", at(12));
        s.buy("vaulting", "mossgrip").unwrap();
        s.add_xp("emberlore", at(3));
        s.buy("emberlore", "cinder_bolt").unwrap();
        s.add_xp("wayfaring", at(40));
        s.auto_spend("wayfaring");
        let b = tree_bonuses(&s, None);
        assert_eq!(b.wall_jump, 1);
        assert_eq!(b.double_jump, 0);
        assert_eq!(b.abilities, vec!["cinder_bolt".to_owned()]);
        assert_eq!(b.map_reveal, 1);
        assert!(b.skill_xp_pct.get("wayfaring").is_some_and(|v| *v > 0));
    }

    #[test]
    fn every_effect_has_text_and_icon() {
        for def in &skills().skills {
            for n in &def.tree {
                for line in describe_node(n, n.ranks) {
                    assert!(!line.is_empty(), "{} / {}", def.id, n.id);
                }
                let icon = node_icon(n);
                if let Some(cat) = icon.strip_prefix("node_") {
                    assert!(NODE_ICON_CATEGORIES.contains(&cat), "{icon}");
                }
            }
        }
        let e = RelicEffect {
            kind: EffectKind::Stat,
            value: 3,
            stat: Some(Stat::Attack),
            ability: None,
        };
        assert_eq!(describe(&e, 2), "+6 Attack");
    }
}
