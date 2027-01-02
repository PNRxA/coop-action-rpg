//! Relics: passive equippables with build-defining effects (`godot/data/relics.json`).
//!
//! Relics are items (id `700 + num`) that live in the bag like any other item and are worn in
//! a small number of relic slots that grows with level. Copies of the same relic combine by the
//! relic's [`StackRule`]; some relics exclude each other. Everything a worn set does is folded
//! into one [`RelicBonuses`] value the game reads.

use std::collections::BTreeMap;

use super::data::{EffectKind, RelicDef, RelicEffect, StackRule, kit};
use crate::logic::stats::StatBlock;

/// Every relic effect, summed over the worn relics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RelicBonuses {
    pub kindle_on_hit_pct: i32,
    pub air_dashes: i32,
    /// Power (percent of Attack) of the wave every swing or shot throws at full HP; 0 = off.
    pub full_hp_wave: i32,
    pub thorns_pct: i32,
    pub magnet_pct: i32,
    pub coin_pct: i32,
    pub iframes_pct: i32,
    pub crit_heal_pct: i32,
    pub airborne_damage_pct: i32,
    pub revive_speed_pct: i32,
    pub revive_hp_pct: i32,
    /// Chance per hit, percent.
    pub on_hit_burn: i32,
    pub on_hit_chill: i32,
    pub on_hit_poison: i32,
    /// Haste after a dash, tenths of a second.
    pub dash_haste: i32,
    pub cooldown_pct: i32,
    pub max_kindle: i32,
    /// Seconds between free shells (Shielded); 0 = off.
    pub periodic_shield: i32,
    pub low_hp_damage_pct: i32,
    pub pogo_damage_pct: i32,
    pub pogo_kindle: i32,
    pub stats: StatBlock,
    /// Percent of Max HP per second, out of combat.
    pub regen_pct: i32,
    pub ability_cost_pct: i32,
    pub status_secs_pct: i32,
    /// Recharge of the lethal-blow save, seconds; 0 = off.
    pub cheat_death: i32,
    pub mend_heal_pct: i32,
    /// Percent less push from gusts and inhales (capped at 80).
    pub wind_ward_pct: i32,
    /// Kindle per second while airborne.
    pub airborne_kindle: i32,
    /// More damage while in water deep enough to float in.
    pub water_damage_pct: i32,
    /// More damage while loose weight works for you (`logic/weight.rs` `swings`).
    pub weight_damage_pct: i32,
    /// Percent less of the extra weight where it is heavy (capped at 80).
    pub weight_ward_pct: i32,
    /// More damage while standing in a light (`Daylight::lights_up`).
    pub light_damage_pct: i32,
    /// More damage on the beat ([`on_beat`]).
    pub beat_damage_pct: i32,
    /// Percent off the time foes' statuses stay on us (capped at 60).
    pub status_shed_pct: i32,
    /// Haste after a kill, tenths of a second.
    pub kill_haste: i32,
    // ---- Skill-tree effects (see `EffectKind`) ----
    pub wall_jump: i32,
    pub double_jump: i32,
    pub weapon_damage_pct: i32,
    pub combo_extra: i32,
    pub reach_pct: i32,
    pub swing_speed_pct: i32,
    pub knockback_pct: i32,
    pub special_power_pct: i32,
    pub crit_damage_pct: i32,
    /// Ranged weapons only: faster refill, more sweet-spot damage, more bounces (read through
    /// `ranged_build::tuned`).
    pub quiver_refill_pct: i32,
    pub sweet_spot_pct: i32,
    pub bounce_extra: i32,
    /// Focuses only (read through `magic_build::tuned`).
    pub glow_cool_pct: i32,
    pub bright_pct: i32,
    pub light_secs_pct: i32,
    pub bright_early: i32,
    pub gutter_pct: i32,
    pub limn_pct: i32,
    pub sprint_pct: i32,
    pub zone_haste_pct: i32,
    pub ability_damage_pct: i32,
    pub mend_cost_pct: i32,
    pub mend_channel_pct: i32,
    pub heal_power_pct: i32,
    pub potion_heal_pct: i32,
    pub upgrade_cost_pct: i32,
    pub reroll_cost_pct: i32,
    pub craft_cost_pct: i32,
    pub salvage_bonus_pct: i32,
    pub material_find_pct: i32,
    pub gear_find_pct: i32,
    pub gem_find_pct: i32,
    pub buy_discount_pct: i32,
    pub sell_bonus_pct: i32,
    pub shop_slots: i32,
    pub map_reveal: i32,
    pub hazard_ward_pct: i32,
    pub aura_damage: i32,
    pub aura_defence: i32,
    pub aura_regen: i32,
    pub aura_power: i32,
    pub shared_xp_pct: i32,
    /// Abilities granted by bought tree nodes (ids).
    pub abilities: Vec<String>,
    /// Bonus XP per skill id (`SkillXpPct` nodes count for their own tree's skill).
    pub skill_xp_pct: BTreeMap<String, i32>,
    /// Profession effects per skill id (`YieldPct`... count for their own tree's skill).
    pub prof: BTreeMap<String, crate::logic::prof::bonus::ProfBonus>,
}

/// The same aggregate serves relics and skill-tree nodes.
pub type Bonuses = RelicBonuses;

/// Caps so stacking can't break the game.
const CAP_COOLDOWN: i32 = 45;
const CAP_COST: i32 = 50;
const CAP_ON_HIT: i32 = 40;

impl RelicBonuses {
    /// Adds one effect (`Ability` and `SkillXpPct` need context: see `skills::effects`).
    pub(crate) fn add(
        &mut self,
        kind: EffectKind,
        v: i32,
        stat: Option<crate::logic::stats::Stat>,
    ) {
        let f = match kind {
            EffectKind::KindleOnHitPct => &mut self.kindle_on_hit_pct,
            EffectKind::AirDashes => &mut self.air_dashes,
            EffectKind::FullHpWave => &mut self.full_hp_wave,
            EffectKind::ThornsPct => &mut self.thorns_pct,
            EffectKind::MagnetPct => &mut self.magnet_pct,
            EffectKind::CoinPct => &mut self.coin_pct,
            EffectKind::IframesPct => &mut self.iframes_pct,
            EffectKind::CritHealPct => &mut self.crit_heal_pct,
            EffectKind::AirborneDamagePct => &mut self.airborne_damage_pct,
            EffectKind::ReviveSpeedPct => &mut self.revive_speed_pct,
            EffectKind::ReviveHpPct => &mut self.revive_hp_pct,
            EffectKind::OnHitBurn => &mut self.on_hit_burn,
            EffectKind::OnHitChill => &mut self.on_hit_chill,
            EffectKind::OnHitPoison => &mut self.on_hit_poison,
            EffectKind::DashHaste => &mut self.dash_haste,
            EffectKind::CooldownPct => &mut self.cooldown_pct,
            EffectKind::MaxKindle => &mut self.max_kindle,
            EffectKind::PeriodicShield => &mut self.periodic_shield,
            EffectKind::LowHpDamagePct => &mut self.low_hp_damage_pct,
            EffectKind::PogoDamagePct => &mut self.pogo_damage_pct,
            EffectKind::PogoKindle => &mut self.pogo_kindle,
            EffectKind::RegenPct => &mut self.regen_pct,
            EffectKind::AbilityCostPct => &mut self.ability_cost_pct,
            EffectKind::StatusSecsPct => &mut self.status_secs_pct,
            EffectKind::CheatDeath => &mut self.cheat_death,
            EffectKind::MendHealPct => &mut self.mend_heal_pct,
            EffectKind::WindWardPct => &mut self.wind_ward_pct,
            EffectKind::AirborneKindle => &mut self.airborne_kindle,
            EffectKind::WaterDamagePct => &mut self.water_damage_pct,
            EffectKind::WeightDamagePct => &mut self.weight_damage_pct,
            EffectKind::WeightWardPct => &mut self.weight_ward_pct,
            EffectKind::LightDamagePct => &mut self.light_damage_pct,
            EffectKind::BeatDamagePct => &mut self.beat_damage_pct,
            EffectKind::StatusShedPct => &mut self.status_shed_pct,
            EffectKind::KillHaste => &mut self.kill_haste,
            EffectKind::WallJump => &mut self.wall_jump,
            EffectKind::DoubleJump => &mut self.double_jump,
            EffectKind::WeaponDamagePct => &mut self.weapon_damage_pct,
            EffectKind::ComboExtra => &mut self.combo_extra,
            EffectKind::ReachPct => &mut self.reach_pct,
            EffectKind::SwingSpeedPct => &mut self.swing_speed_pct,
            EffectKind::KnockbackPct => &mut self.knockback_pct,
            EffectKind::SpecialPowerPct => &mut self.special_power_pct,
            EffectKind::CritDamagePct => &mut self.crit_damage_pct,
            EffectKind::QuiverRefillPct => &mut self.quiver_refill_pct,
            EffectKind::SweetSpotPct => &mut self.sweet_spot_pct,
            EffectKind::BounceExtra => &mut self.bounce_extra,
            EffectKind::GlowCoolPct => &mut self.glow_cool_pct,
            EffectKind::BrightPct => &mut self.bright_pct,
            EffectKind::LightSecsPct => &mut self.light_secs_pct,
            EffectKind::BrightEarly => &mut self.bright_early,
            EffectKind::GutterPct => &mut self.gutter_pct,
            EffectKind::LimnPct => &mut self.limn_pct,
            EffectKind::SprintPct => &mut self.sprint_pct,
            EffectKind::ZoneHastePct => &mut self.zone_haste_pct,
            EffectKind::AbilityDamagePct => &mut self.ability_damage_pct,
            EffectKind::MendCostPct => &mut self.mend_cost_pct,
            EffectKind::MendChannelPct => &mut self.mend_channel_pct,
            EffectKind::HealPowerPct => &mut self.heal_power_pct,
            EffectKind::PotionHealPct => &mut self.potion_heal_pct,
            EffectKind::UpgradeCostPct => &mut self.upgrade_cost_pct,
            EffectKind::RerollCostPct => &mut self.reroll_cost_pct,
            EffectKind::CraftCostPct => &mut self.craft_cost_pct,
            EffectKind::SalvageBonusPct => &mut self.salvage_bonus_pct,
            EffectKind::MaterialFindPct => &mut self.material_find_pct,
            EffectKind::GearFindPct => &mut self.gear_find_pct,
            EffectKind::GemFindPct => &mut self.gem_find_pct,
            EffectKind::BuyDiscountPct => &mut self.buy_discount_pct,
            EffectKind::SellBonusPct => &mut self.sell_bonus_pct,
            EffectKind::ShopSlots => &mut self.shop_slots,
            EffectKind::MapReveal => &mut self.map_reveal,
            EffectKind::HazardWardPct => &mut self.hazard_ward_pct,
            EffectKind::AuraDamage => &mut self.aura_damage,
            EffectKind::AuraDefence => &mut self.aura_defence,
            EffectKind::AuraRegen => &mut self.aura_regen,
            EffectKind::AuraPower => &mut self.aura_power,
            EffectKind::SharedXpPct => &mut self.shared_xp_pct,
            // Need the node's ability id / skill: handled by `skills::effects`.
            EffectKind::Ability | EffectKind::SkillXpPct => return,
            EffectKind::YieldPct
            | EffectKind::WindowPct
            | EffectKind::RareFindPct
            | EffectKind::RespawnPct
            | EffectKind::RichChancePct
            | EffectKind::QualityPct
            | EffectKind::InputSavePct
            | EffectKind::BuffSecsPct
            | EffectKind::BuffPowerPct => return,
            EffectKind::Stat => {
                if let Some(s) = stat {
                    self.stats.add_stat(s, v);
                }
                return;
            }
        };
        *f += v;
    }

    /// Adds another set (relics + skill trees), then re-applies the caps.
    pub fn merged(mut self, o: &RelicBonuses) -> Self {
        macro_rules! sum {
            ($($f:ident),*) => { $( self.$f += o.$f; )* };
        }
        sum!(
            kindle_on_hit_pct,
            air_dashes,
            full_hp_wave,
            thorns_pct,
            magnet_pct,
            coin_pct,
            iframes_pct,
            crit_heal_pct,
            airborne_damage_pct,
            revive_speed_pct,
            revive_hp_pct,
            on_hit_burn,
            on_hit_chill,
            on_hit_poison,
            dash_haste,
            cooldown_pct,
            max_kindle,
            low_hp_damage_pct,
            pogo_damage_pct,
            pogo_kindle,
            regen_pct,
            ability_cost_pct,
            status_secs_pct,
            mend_heal_pct,
            wind_ward_pct,
            airborne_kindle,
            water_damage_pct,
            weight_damage_pct,
            weight_ward_pct,
            light_damage_pct,
            beat_damage_pct,
            status_shed_pct,
            kill_haste,
            wall_jump,
            double_jump,
            weapon_damage_pct,
            combo_extra,
            reach_pct,
            swing_speed_pct,
            knockback_pct,
            special_power_pct,
            crit_damage_pct,
            quiver_refill_pct,
            sweet_spot_pct,
            bounce_extra,
            glow_cool_pct,
            bright_pct,
            light_secs_pct,
            bright_early,
            gutter_pct,
            limn_pct,
            sprint_pct,
            zone_haste_pct,
            ability_damage_pct,
            mend_cost_pct,
            mend_channel_pct,
            heal_power_pct,
            potion_heal_pct,
            upgrade_cost_pct,
            reroll_cost_pct,
            craft_cost_pct,
            salvage_bonus_pct,
            material_find_pct,
            gear_find_pct,
            gem_find_pct,
            buy_discount_pct,
            sell_bonus_pct,
            shop_slots,
            map_reveal,
            hazard_ward_pct,
            aura_damage,
            aura_defence,
            aura_regen,
            aura_power,
            shared_xp_pct
        );
        // Timers: the shortest recharge wins (0 = off).
        for (a, b) in [
            (&mut self.periodic_shield, o.periodic_shield),
            (&mut self.cheat_death, o.cheat_death),
        ] {
            if b > 0 && (*a == 0 || b < *a) {
                *a = b;
            }
        }
        self.stats += o.stats;
        for a in &o.abilities {
            if !self.abilities.contains(a) {
                self.abilities.push(a.clone());
            }
        }
        for (k, v) in &o.skill_xp_pct {
            *self.skill_xp_pct.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &o.prof {
            let e = self.prof.entry(k.clone()).or_default();
            *e = e.merged(v);
        }
        self.clamp()
    }

    pub(crate) fn clamp(mut self) -> Self {
        self.cooldown_pct = self.cooldown_pct.clamp(0, CAP_COOLDOWN);
        self.ability_cost_pct = self.ability_cost_pct.clamp(0, CAP_COST);
        self.on_hit_burn = self.on_hit_burn.clamp(0, CAP_ON_HIT);
        self.on_hit_chill = self.on_hit_chill.clamp(0, CAP_ON_HIT);
        self.on_hit_poison = self.on_hit_poison.clamp(0, CAP_ON_HIT);
        self.air_dashes = self.air_dashes.clamp(0, 2);
        self.combo_extra = self.combo_extra.clamp(0, 2);
        self.mend_cost_pct = self.mend_cost_pct.clamp(0, CAP_COST);
        self.mend_channel_pct = self.mend_channel_pct.clamp(0, 50);
        for f in [
            &mut self.upgrade_cost_pct,
            &mut self.reroll_cost_pct,
            &mut self.craft_cost_pct,
        ] {
            *f = (*f).clamp(0, CAP_COST);
        }
        self.buy_discount_pct = self.buy_discount_pct.clamp(0, 40);
        self.sell_bonus_pct = self.sell_bonus_pct.clamp(0, 100);
        self.hazard_ward_pct = self.hazard_ward_pct.clamp(0, 80);
        self.wind_ward_pct = self.wind_ward_pct.clamp(0, 80);
        self.weight_ward_pct = self.weight_ward_pct.clamp(0, 80);
        self.status_shed_pct = self.status_shed_pct.clamp(0, 60);
        self.airborne_kindle = self.airborne_kindle.clamp(0, 20);
        self.kill_haste = self.kill_haste.clamp(0, 40);
        self.swing_speed_pct = self.swing_speed_pct.clamp(0, 40);
        self.quiver_refill_pct = self.quiver_refill_pct.clamp(0, 60);
        self.sweet_spot_pct = self.sweet_spot_pct.clamp(0, 60);
        self.bounce_extra = self.bounce_extra.clamp(0, 3);
        self.glow_cool_pct = self.glow_cool_pct.clamp(0, 60);
        self.bright_pct = self.bright_pct.clamp(0, 40);
        self.light_secs_pct = self.light_secs_pct.clamp(0, 60);
        self.bright_early = self.bright_early.clamp(0, 25);
        self.gutter_pct = self.gutter_pct.clamp(0, 70);
        self.limn_pct = self.limn_pct.clamp(0, 60);
        self.shop_slots = self.shop_slots.clamp(0, 6);
        for v in self.prof.values_mut() {
            *v = v.clamped();
        }
        self
    }

    /// Profession effects of skill `skill` (zero if none).
    pub fn prof_of(&self, skill: &str) -> crate::logic::prof::bonus::ProfBonus {
        self.prof.get(skill).copied().unwrap_or_default()
    }

    /// Damage multiplier, percent, for a hit in the given situation.
    pub fn damage_pct(&self, airborne: bool, hp_frac: f32, pogo: bool) -> i32 {
        let mut pct = 100;
        if airborne {
            pct += self.airborne_damage_pct;
        }
        if hp_frac <= 1.0 / 3.0 {
            pct += self.low_hp_damage_pct;
        }
        if pogo {
            pct += self.pogo_damage_pct;
        }
        pct
    }

    /// [`Self::damage_pct`] with where and when the blow is struck.
    pub fn damage_pct_in(&self, airborne: bool, hp_frac: f32, pogo: bool, at: Scene) -> i32 {
        let when = |on: bool, pct: i32| if on { pct } else { 0 };
        self.damage_pct(airborne, hp_frac, pogo)
            + when(at.water.deep(), self.water_damage_pct)
            + when(at.loose, self.weight_damage_pct)
            + when(at.lit, self.light_damage_pct)
            + when(at.beat, self.beat_damage_pct)
    }

    /// How long a status that a foe puts on us stays.
    pub fn shed_secs(&self, base: f32) -> f32 {
        base * (100 - self.status_shed_pct) as f32 / 100.0
    }

    /// Ability cooldown after relics (seconds).
    pub fn cooldown(&self, base: f32) -> f32 {
        base * (100 - self.cooldown_pct) as f32 / 100.0
    }

    /// Ability kindle cost after relics.
    pub fn cost(&self, base: f32) -> f32 {
        base * (100 - self.ability_cost_pct) as f32 / 100.0
    }

    /// Status duration after relics (statuses we inflict).
    pub fn status_secs(&self, base: f32) -> f32 {
        base * (100 + self.status_secs_pct.max(0)) as f32 / 100.0
    }
}

/// What of the place and the moment a blow is struck in the relics care for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scene {
    /// Relics that fight in the tide count while the water is deep enough to carry the body.
    pub water: crate::logic::tide::Water,
    /// Loose weight works for us (`weight::swings`).
    pub loose: bool,
    /// We stand in a light (`Daylight::lights_up`).
    pub lit: bool,
    /// [`on_beat`].
    pub beat: bool,
}

/// Seconds between two taps of the Bellman's Beat, on the shared clock: the quarterjacks'.
pub const BEAT: f64 = 4.0;
/// A blow counts from this long before the tap to this long after it.
pub const BEAT_EARLY: f64 = 0.3;
pub const BEAT_LATE: f64 = 0.4;

/// Whether what lands at `clock` lands on the beat.
pub fn on_beat(clock: f64) -> bool {
    let t = clock.rem_euclid(BEAT);
    t <= BEAT_LATE || t >= BEAT - BEAT_EARLY
}

/// How many copies of a relic count, and with which weight each (percent).
fn copy_weights(def: &RelicDef, copies: usize) -> Vec<i32> {
    let max = match def.stack {
        StackRule::Unique => 1,
        _ => usize::from(def.max_copies.max(1)),
    };
    (0..copies.min(max))
        .map(|i| match def.stack {
            StackRule::Diminish => 100 >> i.min(6),
            _ => 100,
        })
        .collect()
}

/// Bonuses of a worn set (relic numbers, duplicates allowed). Unknown numbers are ignored.
pub fn bonuses(worn: &[u16]) -> RelicBonuses {
    let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
    for n in worn {
        *counts.entry(*n).or_default() += 1;
    }
    let mut b = RelicBonuses::default();
    for (num, copies) in counts {
        let Some(def) = kit().relic_by_num(num) else {
            continue;
        };
        for w in copy_weights(def, copies) {
            for e in &def.effects {
                let v = (e.value * w + 50 * e.value.signum()) / 100;
                b.add(e.kind, v, e.stat);
            }
        }
    }
    b.clamp()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelicError {
    NotARelic,
    NoFreeSlot,
    /// Only one copy of this relic may be worn.
    Unique(String),
    /// No more than this many copies.
    TooMany(String, u8),
    /// Can't be worn together.
    Excludes(String, String),
    LevelTooLow(u16),
}

impl std::fmt::Display for RelicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RelicError::NotARelic => write!(f, "that isn't a relic"),
            RelicError::NoFreeSlot => write!(f, "no free relic slot (more come with Total level)"),
            RelicError::Unique(n) => write!(f, "only one {n} can be worn"),
            RelicError::TooMany(n, m) => write!(f, "at most {m} {n} can be worn"),
            RelicError::Excludes(a, b) => write!(f, "{a} can't be worn with {b}"),
            RelicError::LevelTooLow(l) => write!(f, "requires Combat level {l}"),
        }
    }
}

/// Whether relic `new` may join the worn set (`slots` = relic slots unlocked).
pub fn can_wear(worn: &[u16], new: u16, slots: usize, level: u16) -> Result<(), RelicError> {
    let cat = kit();
    let def = cat.relic_by_num(new).ok_or(RelicError::NotARelic)?;
    if level < def.min_level {
        return Err(RelicError::LevelTooLow(def.min_level));
    }
    if worn.len() >= slots {
        return Err(RelicError::NoFreeSlot);
    }
    let copies = worn.iter().filter(|n| **n == new).count();
    match def.stack {
        StackRule::Unique if copies >= 1 => return Err(RelicError::Unique(def.name.clone())),
        StackRule::Add | StackRule::Diminish if copies >= usize::from(def.max_copies.max(1)) => {
            return Err(RelicError::TooMany(def.name.clone(), def.max_copies.max(1)));
        }
        _ => {}
    }
    for other in worn.iter().filter_map(|n| cat.relic_by_num(*n)) {
        if def.excludes.contains(&other.id) || other.excludes.contains(&def.id) {
            return Err(RelicError::Excludes(def.name.clone(), other.name.clone()));
        }
    }
    Ok(())
}

/// One line per effect for tooltips.
pub fn describe(def: &RelicDef) -> Vec<String> {
    def.effects
        .iter()
        .map(|e| describe_effect(e.kind, e.value, e.stat))
        .collect()
}

/// What an effect of `v` does, in words.
pub fn describe_effect(
    kind: EffectKind,
    v: i32,
    stat: Option<crate::logic::stats::Stat>,
) -> String {
    match kind {
        EffectKind::KindleOnHitPct => format!("+{v}% kindle from hits"),
        EffectKind::AirDashes => format!("+{v} air dash"),
        EffectKind::FullHpWave => format!("Full HP: attacks throw a wave ({v}% ATK)"),
        EffectKind::ThornsPct => format!("Thorns: {v}% of damage taken"),
        EffectKind::MagnetPct => format!("+{v}% pickup reach"),
        EffectKind::CoinPct => format!("+{v}% coins"),
        EffectKind::IframesPct => format!("+{v}% invulnerability after a hit"),
        EffectKind::CritHealPct => format!("Crits heal {v}% Max HP"),
        EffectKind::AirborneDamagePct => format!("+{v}% damage while airborne"),
        EffectKind::ReviveSpeedPct => format!("Revive allies {v}% faster"),
        EffectKind::ReviveHpPct => format!("Get up from a revive with +{v}% HP"),
        EffectKind::OnHitBurn => format!("{v}% chance on hit: Burn"),
        EffectKind::OnHitChill => format!("{v}% chance on hit: Chill"),
        EffectKind::OnHitPoison => format!("{v}% chance on hit: Poison"),
        EffectKind::DashHaste => format!("Dash: Haste for {:.1}s", v as f32 / 10.0),
        EffectKind::CooldownPct => format!("-{v}% ability cooldowns"),
        EffectKind::MaxKindle => format!("+{v} max kindle"),
        EffectKind::PeriodicShield => format!("A free shell every {v}s"),
        EffectKind::LowHpDamagePct => format!("+{v}% damage below 1/3 HP"),
        EffectKind::PogoDamagePct => format!("+{v}% down-slash damage"),
        EffectKind::PogoKindle => format!("+{v} kindle per pogo"),
        EffectKind::Stat => stat.map_or_else(String::new, |s| s.format_mod(v)),
        EffectKind::RegenPct => format!("Regenerate {v}% Max HP/s out of combat"),
        EffectKind::AbilityCostPct => format!("-{v}% ability kindle cost"),
        EffectKind::StatusSecsPct => format!("+{v}% status duration"),
        EffectKind::CheatDeath => format!("Survive a lethal blow (every {v}s)"),
        EffectKind::MendHealPct => format!("+{v}% Hearthmend healing"),
        EffectKind::WindWardPct => format!("-{v}% push from gusts and great breaths"),
        EffectKind::AirborneKindle => format!("+{v} kindle per second airborne"),
        EffectKind::KillHaste => format!("Kill: Haste for {:.1}s", v as f32 / 10.0),
        // Skill-tree kinds: the shared wording.
        _ => crate::logic::skills::effects::describe(
            &RelicEffect {
                kind,
                value: v,
                stat,
                ability: None,
            },
            1,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::stats::Stat;

    fn num(id: &str) -> u16 {
        kit().relic_by_id(id).unwrap().num
    }

    #[test]
    fn effects_sum_and_stack_by_rule() {
        let wick = num("ember_wick"); // add, 50, max 2
        let bell = num("hollow_bell"); // diminish, 18, max 2
        let b = bonuses(&[wick]);
        assert_eq!(b.kindle_on_hit_pct, 50);
        assert_eq!(bonuses(&[wick, wick]).kindle_on_hit_pct, 100);
        // Beyond max copies nothing more.
        assert_eq!(bonuses(&[wick, wick, wick]).kindle_on_hit_pct, 100);
        // Diminishing: 18 + 9.
        assert_eq!(bonuses(&[bell, bell]).cooldown_pct, 27);
        // Unique: a second copy adds nothing.
        let plume = num("gale_plume");
        assert_eq!(bonuses(&[plume, plume]).air_dashes, 1);
        // Stat relics feed the stat block, negatives included.
        let rampart = num("rampart_stone");
        let r = bonuses(&[rampart]);
        assert_eq!(r.stats.get(Stat::Defence), 6);
        assert_eq!(r.stats.get(Stat::MoveSpeed), -8);
        // Multi-effect relic.
        let magpie = bonuses(&[num("magpie_charm")]);
        assert!(magpie.magnet_pct > 0 && magpie.coin_pct > 0);
        assert_eq!(bonuses(&[999]), RelicBonuses::default());
    }

    #[test]
    fn wearing_rules() {
        let wick = num("ember_wick");
        let plume = num("gale_plume");
        let lantern = num("brimming_lantern");
        let last = num("lastlight_ember");
        let anklet = num("quickstep_anklet");
        let rampart = num("rampart_stone");
        assert_eq!(can_wear(&[], wick, 1, 1), Ok(()));
        assert_eq!(can_wear(&[wick], wick, 1, 1), Err(RelicError::NoFreeSlot));
        assert_eq!(can_wear(&[wick], wick, 3, 1), Ok(()));
        assert!(matches!(
            can_wear(&[wick, wick], wick, 3, 1),
            Err(RelicError::TooMany(_, 2))
        ));
        assert!(matches!(
            can_wear(&[plume], plume, 3, 30),
            Err(RelicError::Unique(_))
        ));
        // Exclusions both ways.
        assert!(matches!(
            can_wear(&[lantern], last, 3, 30),
            Err(RelicError::Excludes(..))
        ));
        assert!(matches!(
            can_wear(&[last], lantern, 3, 30),
            Err(RelicError::Excludes(..))
        ));
        assert!(matches!(
            can_wear(&[rampart], anklet, 3, 30),
            Err(RelicError::Excludes(..))
        ));
        assert_eq!(can_wear(&[], plume, 3, 1), Err(RelicError::LevelTooLow(6)));
        assert_eq!(can_wear(&[], 999, 3, 1), Err(RelicError::NotARelic));
    }

    /// The beat is the quarterjacks', open for a moment round it, whatever the clock says.
    #[test]
    fn the_beat_comes_round() {
        for n in [0.0, 4.0, 1_700_000_000.0] {
            for (off, on) in [
                (0.0, true),
                (0.39, true),
                (0.41, false),
                (2.0, false),
                (3.69, false),
                (3.71, true),
            ] {
                assert_eq!(on_beat(n + off), on, "{n} + {off}");
            }
        }
        assert!(!on_beat(-1.0) && on_beat(-0.2));
        let open = (0..4000)
            .filter(|i| on_beat(f64::from(*i) / 1000.0))
            .count();
        assert!((650..=750).contains(&open), "{open} ms of 4 s");
    }

    #[test]
    fn damage_cost_and_cooldown_math() {
        let mut b = RelicBonuses {
            airborne_damage_pct: 20,
            low_hp_damage_pct: 35,
            pogo_damage_pct: 40,
            cooldown_pct: 20,
            ability_cost_pct: 25,
            status_secs_pct: 50,
            ..Default::default()
        };
        assert_eq!(b.damage_pct(false, 1.0, false), 100);
        assert_eq!(b.damage_pct(true, 1.0, false), 120);
        assert_eq!(b.damage_pct(true, 0.2, true), 195);
        // The Tide Gauge only counts in water deep enough to float in.
        use crate::logic::tide::{SWIM_DEPTH, Water};
        let g = bonuses(&[num("tide_gauge")]);
        let scene = |depth| Scene {
            water: Water { depth },
            ..Default::default()
        };
        let at = |depth| g.damage_pct_in(false, 1.0, false, scene(depth));
        assert_eq!((at(0.0), at(SWIM_DEPTH - 1.0)), (100, 100));
        assert_eq!(at(SWIM_DEPTH), 135);
        let both = g.clone().merged(&bonuses(&[num("skyborn_feather")]));
        assert_eq!(both.water_damage_pct, 35, "survives merging with the trees");
        // The Plumb Bob only while weight has come loose.
        let p = bonuses(&[num("plumb_bob"), num("loose_thread")])
            .merged(&bonuses(&[num("skyborn_feather")]));
        let at = |loose| {
            let s = Scene {
                loose,
                ..Default::default()
            };
            p.damage_pct_in(false, 1.0, false, s)
        };
        assert_eq!((at(false), at(true)), (100, 135));
        assert_eq!(p.weight_ward_pct, 70);
        // The Eaves': in a light, on the beat, and what sticks to us.
        let e = bonuses(&[num("wake_taper"), num("bellmans_beat"), num("dust_cloth")])
            .merged(&bonuses(&[num("night_light")]));
        let at = |lit, beat| {
            let s = Scene {
                lit,
                beat,
                ..Default::default()
            };
            e.damage_pct_in(false, 1.0, false, s)
        };
        assert_eq!((at(false, false), at(true, false)), (100, 160));
        assert_eq!((at(false, true), at(true, true)), (160, 220));
        assert!((e.shed_secs(4.0) - 2.0).abs() < 1e-4);
        assert!((b.cooldown(10.0) - 8.0).abs() < 1e-4);
        assert!((b.cost(40.0) - 30.0).abs() < 1e-4);
        assert!((b.status_secs(2.0) - 3.0).abs() < 1e-4);
        b.cooldown_pct = 500;
        let b = b.clamp();
        assert_eq!(b.cooldown_pct, CAP_COOLDOWN);
    }

    #[test]
    fn every_relic_describes_itself() {
        for r in &kit().relics {
            let d = describe(r);
            assert_eq!(d.len(), r.effects.len());
            assert!(d.iter().all(|l| !l.is_empty()), "{}", r.id);
        }
    }
}
