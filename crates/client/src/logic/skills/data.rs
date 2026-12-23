//! The skill catalogue (`godot/data/skills.json`): every skill, its XP curve, its tree, the XP
//! sources and caps, the kill-XP split, the combat-level formula and relic slots by total level.
//!
//! Loaded from `res://data/skills.json` at startup ([`install`]); the build embeds the same file
//! as the fallback (tests, a missing or broken file).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::logic::kit::data::{EffectKind, RelicEffect, kit};
use crate::logic::stats::WeaponClass;

pub const SKILLS_EMBEDDED: &str = include_str!("../../../../../godot/data/skills.json");
pub const SKILLS_PATH: &str = "res://data/skills.json";

/// Tree grid size (columns x rows) the UI lays nodes out on.
pub const TREE_COLS: u8 = 5;
pub const TREE_ROWS: u8 = 7;

#[derive(Debug, Clone, Deserialize)]
pub struct Curve {
    pub base: f64,
    /// Added to the level before the power (keeps the first steps from jumping).
    #[serde(default)]
    pub offset: f64,
    pub exp: f64,
    pub linear: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CombatFormula {
    /// Weight of the best weapon skill.
    pub best_weapon: u32,
    /// Weight per other skill id.
    pub terms: BTreeMap<String, u32>,
    pub divisor: u32,
}

/// XP per action (see the `_doc` in skills.json; floats, accumulated fractionally).
#[derive(Debug, Clone, Deserialize)]
pub struct XpRates {
    pub run_px_per_xp: f32,
    pub run_cap_per_sec: f32,
    pub jump: f32,
    pub air_jump: f32,
    pub wall_jump: f32,
    pub dash: f32,
    pub pogo: f32,
    pub deflect: f32,
    pub air_per_sec: f32,
    pub wall_slide_per_sec: f32,
    pub acro_cap_per_sec: f32,
    pub hurt_per_pct_hp: f32,
    pub guarded_hit: f32,
    pub hurt_cap_per_hit: f32,
    pub weapon_hit_base: f32,
    pub weapon_hit_per_level: f32,
    pub weapon_hit_cap_per_sec: f32,
    pub ability_cast_per_kindle: f32,
    pub ability_hit: f32,
    pub kindle_per_xp: f32,
    pub heal_per_pct_hp: f32,
    pub heal_ally_mul: f32,
    pub revive: f32,
    pub craft: f32,
    pub upgrade_base: f32,
    pub upgrade_per_ilvl: f32,
    pub reroll: f32,
    pub salvage: f32,
    pub chest: f32,
    pub breakable: f32,
    pub material: f32,
    pub coins_per_xp: f32,
    pub gleaning_cap_per_sec: f32,
    pub coins_spent_per_xp: f32,
    pub coins_earned_per_xp: f32,
    pub zone_new: f32,
    pub zone_enter: f32,
    pub secret: f32,
    pub shrine: f32,
    /// A waypoint lit for the first time.
    #[serde(default)]
    pub waypoint: f32,
    pub lever: f32,
    pub gate: f32,
    pub near_ally_per_sec: f32,
    pub ally_heal_xp: f32,
    pub assist: f32,
    /// Flat XP sources (chests, forge work, discoveries, revives) grow with the skill's level
    /// by this many percent per level, so they keep pace with the curve.
    pub level_scale_pct: u32,
    /// Professions: base XP of one craft at the kitchen / still / camp-fire, plus this much per
    /// level of the recipe (a recipe's own `xp` overrides both).
    #[serde(default = "default_prof_craft_base")]
    pub prof_craft_base: f32,
    #[serde(default = "default_prof_craft_per_level")]
    pub prof_craft_per_level: f32,
}

fn default_prof_craft_base() -> f32 {
    40.0
}

fn default_prof_craft_per_level() -> f32 {
    9.0
}

/// How a kill's XP is split between the skills used in the fight (see `xp::split_kill`).
#[derive(Debug, Clone, Deserialize)]
pub struct KillSplit {
    /// Kill XP (the game's per-kill XP: enemy kind, zone level, elite) is worth this many
    /// percent in skill XP before the split.
    #[serde(default = "hundred")]
    pub xp_mul_pct: u32,
    /// Share of the kill XP that goes to the skills that dealt damage (weapons / Emberlore).
    pub weapon_pct: u32,
    /// Most of the combat share abilities may take.
    pub kindle_share_max_pct: u32,
    /// Extra for Barkhide when you were hurt within `toughness_window` seconds.
    pub toughness_pct: u32,
    pub toughness_window: f32,
    /// Extra for Kinship when another player also hit it (or landed the kill).
    pub assist_pct: u32,
    /// Extra for Kinship when an ally was near the kill.
    pub near_ally_pct: u32,
    /// Share of the XP from a kill you didn't touch (an ally's), split over the skills you
    /// trained recently (`recent_secs`).
    pub shared_pct: u32,
    pub recent_secs: f32,
    /// Diminishing returns: enemies more than `dim_grace` levels below the skill give
    /// `dim_step_pct` less per further level, down to `dim_min_pct`.
    pub dim_grace: u32,
    pub dim_step_pct: u32,
    pub dim_min_pct: u32,
    /// Bounty XP, percent of the bounty's XP reward, for the goal's skill.
    pub bounty_skill_pct: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuraCfg {
    pub radius: f32,
    pub damage_pct: i32,
    pub defence_pct: i32,
    pub regen_pct: i32,
    pub power_pct: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SprintCfg {
    pub after_secs: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NodeDef {
    pub id: String,
    pub name: String,
    /// Column, row on the tree grid.
    pub pos: (u8, u8),
    #[serde(default = "one")]
    pub ranks: u8,
    #[serde(default = "one")]
    pub cost: u8,
    /// Skill level needed to buy a rank.
    #[serde(default = "one_u16")]
    pub req: u16,
    /// Any one of these must have a rank (none = a root).
    #[serde(default)]
    pub parents: Vec<String>,
    /// Exclusive group: only one node of a group per tree may be bought.
    #[serde(default)]
    pub group: Option<String>,
    pub effects: Vec<RelicEffect>,
    #[serde(default)]
    pub blurb: String,
}

fn hundred() -> u32 {
    100
}

fn one() -> u8 {
    1
}

fn one_u16() -> u16 {
    1
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillDef {
    pub id: String,
    /// Wire id (`GameEvent::SkillLevelUp`): never renumber.
    pub num: u8,
    pub name: String,
    /// Weapon skills: the class (`short_blade`...). Their tree applies only while wielding it.
    #[serde(default)]
    pub weapon: Option<String>,
    #[serde(default)]
    pub blurb: String,
    /// What trains it (shown in the UI).
    #[serde(default)]
    pub sources: String,
    pub tree: Vec<NodeDef>,
    /// Order points are spent in by the old-save migration and the balance sim.
    #[serde(default)]
    pub auto: Vec<String>,
    #[serde(skip)]
    pub class: Option<WeaponClass>,
}

impl SkillDef {
    pub fn node(&self, id: &str) -> Option<&NodeDef> {
        self.tree.iter().find(|n| n.id == id)
    }

    /// Icon atlas key (`assets/ui/ui.json`, tools/artgen).
    pub fn icon_key(&self) -> String {
        format!("skill_{}", self.id)
    }

    /// Point-spending order for automatic spending: `auto`, else tree order.
    pub fn auto_order(&self) -> Vec<&NodeDef> {
        if self.auto.is_empty() {
            self.tree.iter().collect()
        } else {
            self.auto.iter().filter_map(|id| self.node(id)).collect()
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct SkillFile {
    max_level: u16,
    curve: Curve,
    combat_level: CombatFormula,
    relic_slots_by_total: Vec<(u32, u8)>,
    #[serde(default)]
    total_baseline: Option<u32>,
    #[serde(default)]
    respec_coins_per_point: u32,
    xp: XpRates,
    kill: KillSplit,
    aura: AuraCfg,
    sprint: SprintCfg,
    zone_haste_secs: f32,
    skills: Vec<SkillDef>,
}

#[derive(Debug, Clone)]
pub struct SkillCatalog {
    pub max_level: u16,
    pub curve: Curve,
    pub combat: CombatFormula,
    /// Relic slots by Total level as authored (for `total_baseline` skills, see
    /// [`SkillCatalog::total_shift`]).
    pub relic_slots_by_total: Vec<(u32, u8)>,
    /// Number of skills when the Total-level thresholds were set.
    pub total_baseline: u32,
    pub respec_coins_per_point: u32,
    pub xp: XpRates,
    pub kill: KillSplit,
    pub aura: AuraCfg,
    pub sprint: SprintCfg,
    pub zone_haste_secs: f32,
    pub skills: Vec<SkillDef>,
    /// Total XP needed to reach each level (index = level; [0] and [1] are 0).
    thresholds: Vec<u32>,
}

/// Snake-case key of a weapon class (`abilities.json` / `skills.json`).
pub fn class_key(c: WeaponClass) -> &'static str {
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

impl SkillCatalog {
    pub fn parse(text: &str) -> Result<Self, String> {
        let f: SkillFile = serde_json::from_str(text).map_err(|e| format!("skills.json: {e}"))?;
        let mut skills = f.skills;
        for s in &mut skills {
            if let Some(w) = &s.weapon {
                s.class = Some(
                    WeaponClass::ALL
                        .into_iter()
                        .find(|c| class_key(*c) == w)
                        .ok_or_else(|| format!("skill {}: unknown weapon class {w}", s.id))?,
                );
            }
        }
        let max = f.max_level.clamp(2, 200);
        let mut thresholds = vec![0u32; usize::from(max) + 1];
        for l in 2..=max {
            let step = xp_step(&f.curve, l - 1);
            thresholds[usize::from(l)] = thresholds[usize::from(l - 1)].saturating_add(step);
        }
        let baseline = f.total_baseline.unwrap_or(skills.len() as u32);
        let cat = Self {
            max_level: max,
            curve: f.curve,
            combat: f.combat_level,
            relic_slots_by_total: f.relic_slots_by_total,
            total_baseline: baseline,
            respec_coins_per_point: f.respec_coins_per_point,
            xp: f.xp,
            kill: f.kill,
            aura: f.aura,
            sprint: f.sprint,
            zone_haste_secs: f.zone_haste_secs,
            skills,
            thresholds,
        };
        cat.validate()?;
        Ok(cat)
    }

    /// Ids/nums unique, every weapon class has exactly one skill, trees are well-formed
    /// (positions on the grid and unique, parents resolve and sit above, abilities exist,
    /// groups have at least two members).
    fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        let mut nums = BTreeSet::new();
        for s in &self.skills {
            if !ids.insert(s.id.as_str()) || s.num == 0 || !nums.insert(s.num) {
                return Err(format!("skill {}: id or num repeated (or num 0)", s.id));
            }
            let mut nids = BTreeSet::new();
            let mut cells = BTreeSet::new();
            for n in &s.tree {
                if !nids.insert(n.id.as_str()) {
                    return Err(format!("{}: node {} repeated", s.id, n.id));
                }
                if n.pos.0 >= TREE_COLS || n.pos.1 >= TREE_ROWS || !cells.insert(n.pos) {
                    return Err(format!(
                        "{}: node {} off the grid or on another",
                        s.id, n.id
                    ));
                }
                if n.ranks == 0 || n.cost == 0 || n.effects.is_empty() {
                    return Err(format!(
                        "{}: node {} needs ranks, cost, effects",
                        s.id, n.id
                    ));
                }
                for p in &n.parents {
                    let pd = s
                        .node(p)
                        .ok_or_else(|| format!("{}: node {} has unknown parent {p}", s.id, n.id))?;
                    if pd.pos.1 >= n.pos.1 {
                        return Err(format!("{}: parent {p} must sit above {}", s.id, n.id));
                    }
                }
                for e in &n.effects {
                    if e.kind == EffectKind::Ability {
                        let a = e.ability.as_deref().unwrap_or("");
                        if kit().ability(a).is_none() {
                            return Err(format!(
                                "{}: node {} grants unknown ability {a}",
                                s.id, n.id
                            ));
                        }
                    }
                    if e.kind == EffectKind::Stat && e.stat.is_none() {
                        return Err(format!("{}: node {} stat effect without stat", s.id, n.id));
                    }
                }
            }
            let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
            for n in &s.tree {
                if let Some(g) = &n.group {
                    *groups.entry(g).or_default() += 1;
                }
            }
            if let Some((g, _)) = groups.iter().find(|(_, c)| **c < 2) {
                return Err(format!("{}: exclusive group {g} has one node", s.id));
            }
            if !s.tree.iter().any(|n| n.parents.is_empty()) {
                return Err(format!("{}: tree has no root", s.id));
            }
            for a in &s.auto {
                s.node(a)
                    .ok_or_else(|| format!("{}: auto lists unknown node {a}", s.id))?;
            }
        }
        for c in WeaponClass::ALL {
            if self.skills.iter().filter(|s| s.class == Some(c)).count() != 1 {
                return Err(format!("no single skill for weapon class {}", class_key(c)));
            }
        }
        for k in self.combat.terms.keys() {
            if self.skill(k).is_none() {
                return Err(format!("combat_level: unknown skill {k}"));
            }
        }
        if self.combat.divisor == 0 || self.relic_slots_by_total.is_empty() {
            return Err("combat_level.divisor / relic_slots_by_total".into());
        }
        Ok(())
    }

    pub fn skill(&self, id: &str) -> Option<&SkillDef> {
        self.skills.iter().find(|s| s.id == id)
    }

    pub fn skill_by_num(&self, num: u8) -> Option<&SkillDef> {
        self.skills.iter().find(|s| s.num == num)
    }

    /// The skill trained by a weapon class.
    pub fn weapon_skill(&self, c: WeaponClass) -> &SkillDef {
        self.skills
            .iter()
            .find(|s| s.class == Some(c))
            .expect("validated: one skill per class")
    }

    /// XP to go from `level` to `level + 1`.
    pub fn xp_to_next(&self, level: u16) -> u32 {
        xp_step(&self.curve, level.max(1))
    }

    /// Total XP needed to reach `level`.
    pub fn xp_for_level(&self, level: u16) -> u32 {
        self.thresholds[usize::from(level.clamp(1, self.max_level))]
    }

    /// Level reached with `xp` total XP.
    pub fn level_for_xp(&self, xp: u32) -> u16 {
        // thresholds is ascending: the last level whose threshold <= xp.
        let i = self.thresholds.partition_point(|t| *t <= xp);
        (i.saturating_sub(1) as u16).clamp(1, self.max_level)
    }

    /// How far every Total-level threshold moved since it was authored: each skill added later
    /// starts at level 1 and so adds 1 to everyone's Total. Shifting the thresholds by the
    /// same amount keeps every character's relic slots and milestones exactly as they were.
    pub fn total_shift(&self) -> u32 {
        self.min_total().saturating_sub(self.total_baseline)
    }

    /// Relic slot thresholds (Total level, slots) in today's Totals.
    pub fn relic_slot_thresholds(&self) -> Vec<(u32, u8)> {
        let shift = self.total_shift();
        self.relic_slots_by_total
            .iter()
            .map(|(t, n)| (if *t == 0 { 0 } else { t + shift }, *n))
            .collect()
    }

    /// Relic slots unlocked at a total level.
    pub fn relic_slots(&self, total: u32) -> usize {
        self.relic_slot_thresholds()
            .iter()
            .filter(|(t, _)| *t <= total)
            .map(|(_, n)| usize::from(*n))
            .max()
            .unwrap_or(1)
    }

    /// Total level of a fresh character (every skill at 1).
    pub fn min_total(&self) -> u32 {
        self.skills.len() as u32
    }

    /// Total level with every skill maxed.
    pub fn max_total(&self) -> u32 {
        self.skills.len() as u32 * u32::from(self.max_level)
    }
}

fn xp_step(c: &Curve, level: u16) -> u32 {
    let l = f64::from(level.max(1));
    (c.base * (l + c.offset).powf(c.exp) + c.linear * l)
        .round()
        .max(1.0) as u32
}

static CATALOG: OnceLock<SkillCatalog> = OnceLock::new();

/// Installs the skill catalogue from the game's data file (call once at startup, after the
/// kit data: trees grant abilities).
pub fn install(text: &str) -> Result<(), String> {
    let cat = SkillCatalog::parse(text)?;
    CATALOG
        .set(cat)
        .map_err(|_| "skill catalogue already installed".to_owned())
}

pub fn skills() -> &'static SkillCatalog {
    CATALOG
        .get_or_init(|| SkillCatalog::parse(SKILLS_EMBEDDED).expect("embedded skills.json parses"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_is_complete() {
        let c = SkillCatalog::parse(SKILLS_EMBEDDED).unwrap();
        assert_eq!(
            c.skills.len(),
            30,
            "8 melee + 3 ranged + 3 magic weapon skills + 10 others + 6 professions"
        );
        for s in &c.skills {
            assert!(
                (10..=16).contains(&s.tree.len()),
                "{}: {} nodes",
                s.id,
                s.tree.len()
            );
            assert!(
                s.tree.iter().any(|n| n.group.is_some()),
                "{}: no choice",
                s.id
            );
            assert!(s.tree.iter().any(|n| n.req >= 40), "{}: no capstone", s.id);
            // Points at max level cover (nearly) every node except one side of the choice.
            let all: u32 = s
                .tree
                .iter()
                .map(|n| u32::from(n.ranks) * u32::from(n.cost))
                .sum();
            let points = u32::from(c.max_level) - 1;
            assert!(
                all + 10 > points && all <= points + 6,
                "{}: {all} points",
                s.id
            );
        }
        // The old level unlocks live in trees now.
        let has = |skill: &str, kind: EffectKind| {
            c.skill(skill)
                .unwrap()
                .tree
                .iter()
                .any(|n| n.effects.iter().any(|e| e.kind == kind))
        };
        assert!(has("vaulting", EffectKind::WallJump));
        assert!(has("vaulting", EffectKind::DoubleJump));
        assert!(has("emberlore", EffectKind::Ability));
        assert_eq!(c.min_total(), 30);
        assert_eq!(
            c.total_shift(),
            12,
            "6 professions, 3 ranged and 3 magic skills were added after 18 skills"
        );
    }

    #[test]
    fn curve_is_smooth_and_monotonic() {
        let c = skills();
        assert_eq!(c.level_for_xp(0), 1);
        let mut prev = 0;
        for l in 1..c.max_level {
            let step = c.xp_to_next(l);
            assert!(step > prev, "xp_to_next must grow ({l})");
            // Smooth: no step more than 65% bigger than the one before.
            if l > 1 {
                assert!(step * 100 <= prev * 165, "jump at {l}: {prev} -> {step}");
            }
            prev = step;
            assert_eq!(c.level_for_xp(c.xp_for_level(l)), l);
            assert_eq!(c.level_for_xp(c.xp_for_level(l + 1) - 1), l);
        }
        assert_eq!(c.level_for_xp(u32::MAX), c.max_level);
        assert_eq!(c.xp_for_level(c.max_level + 5), c.xp_for_level(c.max_level));
    }

    #[test]
    fn bad_trees_are_rejected() {
        let bad = SKILLS_EMBEDDED.replacen("\"num\": 2,", "\"num\": 1,", 1);
        assert!(SkillCatalog::parse(&bad).is_err(), "repeated num");
        let bad = SKILLS_EMBEDDED.replacen(
            "\"parents\": [\"thornblade_grip\"]",
            "\"parents\": [\"nowhere\"]",
            1,
        );
        assert!(SkillCatalog::parse(&bad).is_err(), "unknown parent");
        let bad = SKILLS_EMBEDDED.replacen("\"ability\": \"cinder_bolt\"", "\"ability\": \"x\"", 1);
        assert!(SkillCatalog::parse(&bad).is_err(), "unknown ability");
        let bad = SKILLS_EMBEDDED.replacen("\"weapon\": \"hammer\"", "\"weapon\": \"axe\"", 1);
        assert!(
            SkillCatalog::parse(&bad).is_err(),
            "two skills for one class"
        );
    }

    #[test]
    fn relic_slots_grow_with_total_level() {
        let c = skills();
        assert_eq!(c.relic_slots(c.min_total()), 1);
        assert!(c.relic_slots(500) > c.relic_slots(60));
    }

    /// Adding skills must not change anyone's relic slots: a character's old Total (the 18
    /// original skills) against the authored thresholds gives the same slots as its new Total
    /// (every added skill at level 1) against the shifted ones.
    #[test]
    fn added_skills_keep_relic_entitlements() {
        let c = skills();
        let added = c.min_total() - c.total_baseline;
        for old_total in c.total_baseline..=(c.total_baseline * 50) {
            let authored = c
                .relic_slots_by_total
                .iter()
                .filter(|(t, _)| *t <= old_total)
                .map(|(_, n)| usize::from(*n))
                .max()
                .unwrap_or(1);
            assert_eq!(
                c.relic_slots(old_total + added),
                authored,
                "old total {old_total}"
            );
        }
    }
}
