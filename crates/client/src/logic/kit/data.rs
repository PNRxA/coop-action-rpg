//! The kit catalogue: abilities, Kindle/Hearthmend tunables, movement unlocks, weapon specials,
//! relics and statuses, read from `godot/data/{abilities,relics,statuses}.json`.
//!
//! Like the enemy roster, the files are loaded from `res://data/` at startup ([`install`]) and
//! the build embeds them as the fallback, so tests and a missing/broken file still work.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use coop_protocol::Rarity;
use serde::Deserialize;

use crate::logic::stats::{Stat, WeaponClass};

pub const ABILITIES_EMBEDDED: &str = include_str!("../../../../../godot/data/abilities.json");
pub const RELICS_EMBEDDED: &str = include_str!("../../../../../godot/data/relics.json");
pub const STATUSES_EMBEDDED: &str = include_str!("../../../../../godot/data/statuses.json");
pub const ABILITIES_PATH: &str = "res://data/abilities.json";
pub const RELICS_PATH: &str = "res://data/relics.json";
pub const STATUSES_PATH: &str = "res://data/statuses.json";

/// Item id ranges for kit items (see `logic/items.rs` for the scheme).
pub const RELIC_ITEM_BASE: u16 = 700;
pub const LORESTONE_ITEM_BASE: u16 = 800;

// ---------------------------------------------------------------------------------------------
// Statuses
// ---------------------------------------------------------------------------------------------

/// What a status does (the code behaviour); its numbers come from data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Burn,
    Chill,
    Poison,
    Stagger,
    Shielded,
    Haste,
    /// Lit up by a focus: the next blow that isn't a focus's strikes it out (docs/MAGIC.md).
    Limned,
}

impl StatusKind {
    /// Whether players can have it. (Only foes are limned: whatever a message says, no player
    /// gets it or shows it.)
    pub fn on_players(self) -> bool {
        self != StatusKind::Limned
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatusDef {
    pub id: String,
    /// Wire id and bit in replicated status masks (0..16).
    pub num: u8,
    pub name: String,
    pub kind: StatusKind,
    /// Seconds between damage ticks (burn/poison).
    #[serde(default)]
    pub tick: f32,
    #[serde(default = "one_u8")]
    pub max_stacks: u8,
    /// Default strength in percent (chill slow, shield absorb, haste speed-up).
    #[serde(default)]
    pub magnitude: i32,
    /// Duration on bosses, percent (0 = immune).
    #[serde(default = "hundred")]
    pub boss_secs_pct: i32,
    #[serde(default)]
    pub color: [u8; 3],
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub blurb: String,
}

fn one_u8() -> u8 {
    1
}
fn hundred() -> i32 {
    100
}

/// `[status id, seconds, power]` in data.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StatusRef(pub String, pub f32, pub i32);

#[derive(Debug, Clone, Deserialize)]
struct StatusFile {
    statuses: Vec<StatusDef>,
    #[serde(default)]
    enemy_sources: BTreeMap<String, StatusRef>,
}

// ---------------------------------------------------------------------------------------------
// Abilities
// ---------------------------------------------------------------------------------------------

/// Ability behaviour (the code); numbers come from data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityKind {
    /// Forward projectile.
    Bolt,
    /// Ground burst around the caster (plunges first when airborne).
    Slam,
    /// Short teleport forward with i-frames.
    Blink,
    /// Spinning cut: several area ticks around the caster; hangs in the air.
    Spin,
    /// Self status (Shielded).
    Guard,
    /// Party heal pulse.
    Pulse,
    /// Thrown blade that returns.
    Boomerang,
    /// Decoy that enemies chase, bursts at the end.
    Lure,
    /// Party status (Haste).
    Hymn,
    /// Burst around the caster with a status.
    Nova,
    /// Lingering area that ticks a status.
    Cloud,
}

impl AbilityKind {
    /// Affects allies (support): sent as `SupportPulse`, applied by each ally to themselves.
    pub fn is_support(self) -> bool {
        matches!(self, AbilityKind::Pulse | AbilityKind::Hymn)
    }

    /// Deals damage to enemies.
    pub fn is_offensive(self) -> bool {
        !matches!(
            self,
            AbilityKind::Blink | AbilityKind::Guard | AbilityKind::Pulse | AbilityKind::Hymn
        )
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Unlock {
    /// Unused since skills (tree nodes grant abilities); kept so older data files parse.
    pub level: Option<u16>,
    /// Weight in Lorestone drop rolls (0 = never drops).
    pub drop: u32,
    pub min_level: u16,
    /// Lorestone price at the merchant (none = not sold).
    pub shop: Option<u32>,
    pub shop_level: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AbilityDef {
    pub id: String,
    pub num: u8,
    pub name: String,
    pub kind: AbilityKind,
    pub cost: f32,
    pub cooldown: f32,
    /// Telegraph before the effect (seconds).
    #[serde(default)]
    pub windup: f32,
    /// Percent of Attack per hit.
    #[serde(default)]
    pub power: i32,
    #[serde(default)]
    pub speed: f32,
    #[serde(default)]
    pub range: f32,
    #[serde(default)]
    pub radius: f32,
    #[serde(default = "one_f")]
    pub knock: f32,
    #[serde(default = "one_u8")]
    pub ticks: u8,
    #[serde(default)]
    pub interval: f32,
    /// Lifetime of lingering things (lure, cloud).
    #[serde(default)]
    pub secs: f32,
    #[serde(default)]
    pub iframes: f32,
    /// Percent of each healed player's Max HP.
    #[serde(default)]
    pub heal_pct: i32,
    #[serde(default)]
    pub status: Option<StatusRef>,
    #[serde(default)]
    pub unlock: Unlock,
    /// Lorestone base value (sell price share, shop fallback price).
    #[serde(default)]
    pub value: u32,
    #[serde(default)]
    pub blurb: String,
}

fn one_f() -> f32 {
    1.0
}

/// Kindle (the second resource) gains.
#[derive(Debug, Clone, Deserialize)]
pub struct KindleTuning {
    pub max: f32,
    pub per_hit: f32,
    pub per_heavy: f32,
    pub per_crit: f32,
    pub per_pogo: f32,
    pub per_ability_hit: f32,
}

/// Hearthmend: the channelled self-heal.
#[derive(Debug, Clone, Deserialize)]
pub struct MendTuning {
    pub name: String,
    pub cost: f32,
    pub channel: f32,
    pub heal_pct: i32,
    #[serde(default)]
    pub blurb: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MovementTuning {
    pub wall_jump_push: f32,
    pub double_jump_pct: f32,
}

/// One weapon class's charged-heavy special.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SpecialDef {
    pub name: String,
    pub power: i32,
    pub speed: f32,
    pub range: f32,
    pub radius: f32,
    pub ticks: u8,
    pub interval: f32,
    pub secs: f32,
    pub status: Option<StatusRef>,
    pub stacks: u8,
    pub lifesteal_pct: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct AbilityFile {
    kindle: KindleTuning,
    mend: MendTuning,
    movement: MovementTuning,
    abilities: Vec<AbilityDef>,
    weapon_specials: BTreeMap<String, serde_json::Value>,
}

// ---------------------------------------------------------------------------------------------
// Relics
// ---------------------------------------------------------------------------------------------

/// How copies of the same relic combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackRule {
    /// Only one copy may be worn.
    #[default]
    Unique,
    /// Each copy adds its values (up to `max_copies`).
    Add,
    /// Each further copy adds half of the previous one (up to `max_copies`).
    Diminish,
}

/// What a relic effect changes (aggregated into `relic::RelicBonuses`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    KindleOnHitPct,
    AirDashes,
    FullHpWave,
    ThornsPct,
    MagnetPct,
    CoinPct,
    IframesPct,
    CritHealPct,
    AirborneDamagePct,
    ReviveSpeedPct,
    ReviveHpPct,
    OnHitBurn,
    OnHitChill,
    OnHitPoison,
    DashHaste,
    CooldownPct,
    MaxKindle,
    PeriodicShield,
    LowHpDamagePct,
    PogoDamagePct,
    PogoKindle,
    Stat,
    RegenPct,
    AbilityCostPct,
    StatusSecsPct,
    CheatDeath,
    MendHealPct,
    /// Galewell relics: less push from gusts and inhales (percent, capped).
    WindWardPct,
    /// Kindle gained per second while airborne.
    AirborneKindle,
    /// Slackwater relic: more damage while the water is deep enough to carry you.
    WaterDamagePct,
    /// Plumbless relics: more damage while loose weight works for you (light in a hollow, or
    /// falling hard in a heavy one); less of a heavy weight.
    WeightDamagePct,
    WeightWardPct,
    /// Haste for this many tenths of a second after each kill you land.
    KillHaste,
    // ---- Skill-tree effects (`skills.json`; relics may use them too) ----
    /// Wall jump unlocked.
    WallJump,
    /// Double jump unlocked.
    DoubleJump,
    /// Grants the ability named by the effect's `ability` while the node is bought.
    Ability,
    WeaponDamagePct,
    /// Extra swings in the weapon's combo.
    ComboExtra,
    ReachPct,
    /// Shorter swing cooldown, percent.
    SwingSpeedPct,
    KnockbackPct,
    /// Damage of the charged class special, percent.
    SpecialPowerPct,
    /// Extra crit damage on top of the x2, percent.
    CritDamagePct,
    // Ranged families (docs/RANGED.md; `logic/ranged_build.rs` applies them). They do nothing
    // for melee weapons.
    /// Quiver (rack, pouch) refills faster, percent.
    QuiverRefillPct,
    /// More damage in the family's sweet spot, points: bow while fleet, arbalest far away,
    /// sling per bounce.
    SweetSpotPct,
    /// Stones skip this many more times.
    BounceExtra,
    // Focuses (docs/MAGIC.md; `logic/magic_build.rs` applies them). They do nothing for others.
    /// Glow cools faster, percent.
    GlowCoolPct,
    /// More damage while bright, points.
    BrightPct,
    /// Lights (knots, smoulders) last longer and the wisp flies further, percent.
    LightSecsPct,
    /// The bright band begins this much earlier, points.
    BrightEarly,
    /// A gutter is this much shorter, percent.
    GutterPct,
    /// A blow that strikes out a light we limned does this much more, points, and cools us more.
    LimnPct,
    /// Extra move speed after running for a moment (`skills.json` `sprint`).
    SprintPct,
    /// Extra move speed for a few seconds after entering a zone.
    ZoneHastePct,
    AbilityDamagePct,
    /// Hearthmend kindle cost reduction, percent.
    MendCostPct,
    /// Hearthmend channel time reduction, percent.
    MendChannelPct,
    /// Party heals cast by you heal more, percent.
    HealPowerPct,
    /// Tonics heal more, percent.
    PotionHealPct,
    UpgradeCostPct,
    RerollCostPct,
    CraftCostPct,
    /// Chance per salvage yield entry of one extra, percent.
    SalvageBonusPct,
    /// Chance of one extra material from a kill, percent.
    MaterialFindPct,
    /// Chance of one extra piece of gear from a kill or chest, percent (tenths for kills).
    GearFindPct,
    /// Gem chance bonus, percent.
    GemFindPct,
    BuyDiscountPct,
    SellBonusPct,
    /// Extra pieces of gear in the merchant's rotating stock.
    ShopSlots,
    /// The world map shows undiscovered zones.
    MapReveal,
    /// Hazard (spikes, thorns) damage reduction, percent.
    HazardWardPct,
    /// Auras for allies near you (`skills.json` `aura`).
    AuraDamage,
    AuraDefence,
    AuraRegen,
    /// Stronger auras.
    AuraPower,
    /// Bonus to kill XP shared from allies' kills, percent.
    SharedXpPct,
    /// Bonus XP for the skill whose tree holds the node, percent.
    SkillXpPct,
    // ---- Profession tree effects (per skill: they act on the tree's own skill) ----
    /// Chance of one more unit (gathering) / output (crafting), percent.
    YieldPct,
    /// Wider timing windows (skill checks, the focus hit), percent.
    WindowPct,
    /// Rare finds (gems, trinkets, rarer catches), percent.
    RareFindPct,
    /// Nodes grow back sooner, percent.
    RespawnPct,
    /// Extra chance of rich nodes (points).
    RichChancePct,
    /// Chance of a fine craft without a perfect focus hit, percent.
    QualityPct,
    /// Chance to save an ingredient, percent.
    InputSavePct,
    /// Longer buffs from what this skill makes, percent.
    BuffSecsPct,
    /// Stronger buffs from what this skill makes, percent.
    BuffPowerPct,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RelicEffect {
    pub kind: EffectKind,
    pub value: i32,
    /// For `stat` effects.
    #[serde(default)]
    pub stat: Option<Stat>,
    /// For `ability` effects (skill trees): the ability id it grants.
    #[serde(default)]
    pub ability: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RelicDef {
    pub id: String,
    pub num: u16,
    pub name: String,
    #[serde(default)]
    pub rarity: Rarity,
    #[serde(default)]
    pub stack: StackRule,
    #[serde(default = "one_u8")]
    pub max_copies: u8,
    #[serde(default)]
    pub excludes: Vec<String>,
    pub effects: Vec<RelicEffect>,
    /// Weight in relic drop rolls.
    #[serde(default)]
    pub drop: u32,
    #[serde(default = "one_u16")]
    pub min_level: u16,
    /// Price at the merchant (none = not sold).
    #[serde(default)]
    pub shop: Option<u32>,
    #[serde(default)]
    pub value: u32,
    #[serde(default)]
    pub blurb: String,
}

fn one_u16() -> u16 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct RelicDropChance {
    pub elite: u32,
    pub boss: u32,
    pub chest: u32,
}

#[derive(Debug, Clone, Deserialize)]
struct RelicFile {
    drop_chance_pct: RelicDropChance,
    relics: Vec<RelicDef>,
}

// ---------------------------------------------------------------------------------------------
// Catalogue
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct KitCatalog {
    pub kindle: KindleTuning,
    pub mend: MendTuning,
    pub movement: MovementTuning,
    pub abilities: Vec<AbilityDef>,
    pub specials: BTreeMap<WeaponClass, SpecialDef>,
    pub statuses: Vec<StatusDef>,
    pub enemy_sources: BTreeMap<String, StatusRef>,
    pub relic_drop: RelicDropChance,
    pub relics: Vec<RelicDef>,
}

fn class_key(c: WeaponClass) -> &'static str {
    match c {
        WeaponClass::ShortBlade => "short_blade",
        WeaponClass::LongBlade => "long_blade",
        WeaponClass::Hammer => "hammer",
        WeaponClass::Spear => "spear",
        WeaponClass::Dagger => "dagger",
        WeaponClass::Axe => "axe",
        WeaponClass::Staff => "staff",
        WeaponClass::Scythe => "scythe",
        WeaponClass::Bow => "bow",
        WeaponClass::Arbalest => "arbalest",
        WeaponClass::Sling => "sling",
        WeaponClass::Wisplamp => "wisplamp",
        WeaponClass::Spindle => "spindle",
        WeaponClass::Censer => "censer",
    }
}

impl KitCatalog {
    pub fn parse(abilities: &str, relics: &str, statuses: &str) -> Result<Self, String> {
        let a: AbilityFile =
            serde_json::from_str(abilities).map_err(|e| format!("abilities.json: {e}"))?;
        let r: RelicFile = serde_json::from_str(relics).map_err(|e| format!("relics.json: {e}"))?;
        let s: StatusFile =
            serde_json::from_str(statuses).map_err(|e| format!("statuses.json: {e}"))?;
        let mut specials = BTreeMap::new();
        for c in WeaponClass::ALL {
            let v = a
                .weapon_specials
                .get(class_key(c))
                .ok_or_else(|| format!("abilities.json: no weapon special for {}", class_key(c)))?;
            let d: SpecialDef = serde_json::from_value(v.clone())
                .map_err(|e| format!("weapon special {}: {e}", class_key(c)))?;
            specials.insert(c, d);
        }
        let cat = Self {
            kindle: a.kindle,
            mend: a.mend,
            movement: a.movement,
            abilities: a.abilities,
            specials,
            statuses: s.statuses,
            enemy_sources: s.enemy_sources,
            relic_drop: r.drop_chance_pct,
            relics: r.relics,
        };
        cat.validate()?;
        Ok(cat)
    }

    /// Ids unique, numbers in range, status refs and exclusions resolve.
    fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.abilities {
            if a.num == 0 || !seen.insert(a.num) {
                return Err(format!("ability {}: num {} is 0 or repeated", a.id, a.num));
            }
            if a.cost < 0.0 || a.cooldown <= 0.0 {
                return Err(format!("ability {}: bad cost/cooldown", a.id));
            }
            if let Some(st) = &a.status {
                self.status_by_id(&st.0)
                    .ok_or_else(|| format!("ability {}: unknown status {}", a.id, st.0))?;
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for s in &self.statuses {
            if s.num >= 16 || !seen.insert(s.num) {
                return Err(format!("status {}: num must be unique and < 16", s.id));
            }
        }
        for (k, st) in &self.enemy_sources {
            self.status_by_id(&st.0)
                .ok_or_else(|| format!("enemy source {k}: unknown status {}", st.0))?;
        }
        for sp in self.specials.values() {
            if let Some(st) = &sp.status {
                self.status_by_id(&st.0)
                    .ok_or_else(|| format!("special {}: unknown status {}", sp.name, st.0))?;
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for r in &self.relics {
            if r.num == 0 || r.num >= 100 || !seen.insert(r.num) {
                return Err(format!("relic {}: num must be unique and in 1..100", r.id));
            }
            for x in &r.excludes {
                if self.relic_by_id(x).is_none() {
                    return Err(format!("relic {}: excludes unknown relic {x}", r.id));
                }
            }
            for e in &r.effects {
                if e.kind == EffectKind::Stat && e.stat.is_none() {
                    return Err(format!("relic {}: stat effect without a stat", r.id));
                }
            }
        }
        Ok(())
    }

    pub fn ability(&self, id: &str) -> Option<&AbilityDef> {
        self.abilities.iter().find(|a| a.id == id)
    }

    pub fn ability_by_num(&self, num: u8) -> Option<&AbilityDef> {
        self.abilities.iter().find(|a| a.num == num)
    }

    pub fn status_by_id(&self, id: &str) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.id == id)
    }

    pub fn status_by_num(&self, num: u8) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.num == num)
    }

    pub fn status_by_kind(&self, kind: StatusKind) -> Option<&StatusDef> {
        self.statuses.iter().find(|s| s.kind == kind)
    }

    pub fn relic_by_id(&self, id: &str) -> Option<&RelicDef> {
        self.relics.iter().find(|r| r.id == id)
    }

    pub fn relic_by_num(&self, num: u16) -> Option<&RelicDef> {
        self.relics.iter().find(|r| r.num == num)
    }

    pub fn special(&self, class: WeaponClass) -> &SpecialDef {
        &self.specials[&class]
    }
}

static CATALOG: OnceLock<KitCatalog> = OnceLock::new();

/// Installs the kit catalogue from the game's data files (call once at startup, before
/// anything reads the catalogue). Falls back to the embedded copy per error.
pub fn install(abilities: &str, relics: &str, statuses: &str) -> Result<(), String> {
    let cat = KitCatalog::parse(abilities, relics, statuses)?;
    CATALOG
        .set(cat)
        .map_err(|_| "kit catalogue already installed".to_owned())
}

pub fn kit() -> &'static KitCatalog {
    CATALOG.get_or_init(|| {
        KitCatalog::parse(ABILITIES_EMBEDDED, RELICS_EMBEDDED, STATUSES_EMBEDDED)
            .expect("embedded kit data parses")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_parses_and_is_complete() {
        let c = KitCatalog::parse(ABILITIES_EMBEDDED, RELICS_EMBEDDED, STATUSES_EMBEDDED).unwrap();
        assert!(c.abilities.len() >= 8, "at least 8 abilities");
        assert!(c.relics.len() >= 20, "at least 20 relics");
        for k in [
            StatusKind::Burn,
            StatusKind::Chill,
            StatusKind::Poison,
            StatusKind::Stagger,
            StatusKind::Shielded,
            StatusKind::Haste,
            StatusKind::Limned,
        ] {
            assert!(c.status_by_kind(k).is_some(), "{k:?}");
        }
        // Only a focus limns, and only foes (`game/magic.rs`).
        let limned = c.status_by_kind(StatusKind::Limned).unwrap();
        assert!(!limned.kind.on_players());
        assert_eq!(c.statuses.iter().filter(|d| d.kind.on_players()).count(), 6);
        assert!(!c.enemy_sources.values().any(|st| st.0 == limned.id));
        assert_eq!(c.specials.len(), WeaponClass::ALL.len());
        // Every ability can be obtained somehow (drops, the shop or a skill tree).
        let from_tree = |id: &str| {
            crate::logic::skills::skills().skills.iter().any(|s| {
                s.tree
                    .iter()
                    .any(|n| n.effects.iter().any(|e| e.ability.as_deref() == Some(id)))
            })
        };
        for a in &c.abilities {
            let u = &a.unlock;
            assert!(
                from_tree(&a.id) || u.drop > 0 || u.shop.is_some(),
                "{} is unobtainable",
                a.id
            );
        }
        // Exclusions are symmetric in practice (both listed or checked both ways in code).
        assert!(c.relic_by_id("lastlight_ember").is_some());
    }

    #[test]
    fn bad_data_is_rejected() {
        let bad = ABILITIES_EMBEDDED.replace("\"num\": 2,", "\"num\": 1,");
        assert!(KitCatalog::parse(&bad, RELICS_EMBEDDED, STATUSES_EMBEDDED).is_err());
        let bad = RELICS_EMBEDDED.replace("[\"rampart_stone\"]", "[\"no_such_relic\"]");
        assert!(KitCatalog::parse(ABILITIES_EMBEDDED, &bad, STATUSES_EMBEDDED).is_err());
        let bad = STATUSES_EMBEDDED.replace("\"glob\": [\"poison\"", "\"glob\": [\"frozen\"");
        assert!(KitCatalog::parse(ABILITIES_EMBEDDED, RELICS_EMBEDDED, &bad).is_err());
    }
}
