//! The professions catalogue (`godot/data/professions.json`): gathered and refined materials,
//! meals / tonics / coatings / bombs / recipe notes, crafted gear, resource nodes, fish and the
//! mini-game tuning. Loaded from `res://data/professions.json` at startup ([`install`]); the
//! build embeds the same file as the fallback (tests, a missing or broken file).
//!
//! Item id ranges (see `logic/items.rs` for the older ones):
//! `1000-1099` gathered materials, `1100-1199` refined materials, `1200-1299` meals and feasts,
//! `1300-1349` tonics / coatings / bombs, `1350-1399` recipe notes, `1400-1499` crafted
//! weapons, `1500-1599` crafted armour.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use coop_protocol::{EquipSlot, Slot};
use serde::Deserialize;

use crate::logic::items::{DefId, ItemDef, ItemKind, PotionEffect};
use crate::logic::skills::data::class_key;
use crate::logic::stats::{Stat, WeaponClass};

pub const PROFESSIONS_EMBEDDED: &str = include_str!("../../../../../godot/data/professions.json");
pub const PROFESSIONS_PATH: &str = "res://data/professions.json";

/// First and last item id the professions own.
pub const PROF_ITEM_MIN: DefId = 1000;
pub const PROF_ITEM_MAX: DefId = 1599;

/// Skill ids of the professions (`skills.json`).
pub mod ids {
    pub const DELVING: &str = "delving";
    pub const FORAGING: &str = "foraging";
    pub const ANGLING: &str = "angling";
    pub const SCROUNGING: &str = "scrounging";
    pub const HEARTHCRAFT: &str = "hearthcraft";
    pub const STILLWORK: &str = "stillwork";
    pub const ANVILWORK: &str = "anvilwork";
    pub const GATHERING: [&str; 4] = [DELVING, FORAGING, ANGLING, SCROUNGING];
    pub const PRODUCTION: [&str; 3] = [HEARTHCRAFT, STILLWORK, ANVILWORK];
}

/// The skill check a node asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameKind {
    /// Delving: timed strikes on a sweeping marker (sweet spot).
    Strike,
    /// Foraging: cut when the plant is ripe (a closing/opening pulse).
    Cut,
    /// Angling: keep the line's tension in a band while reeling in (two buttons).
    Reel,
    /// Scrounging: pry in the shown direction before the beat runs out.
    Pry,
}

impl GameKind {
    pub fn verb(self) -> &'static str {
        match self {
            GameKind::Strike => "mine",
            GameKind::Cut => "harvest",
            GameKind::Reel => "fish",
            GameKind::Pry => "scrounge",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MaterialDef {
    pub id: DefId,
    pub name: String,
    pub value: u32,
    pub icon: String,
    #[serde(default)]
    pub blurb: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsumableKind {
    /// A timed personal buff (one meal at a time).
    Meal,
    /// Cooked at a camp-fire for everyone nearby (never an item in the bag).
    Feast,
    /// Heals at once (works with the quick-potion button).
    Tonic,
    /// Weapon hits may apply a status for a while (one coating at a time).
    Coating,
    /// Thrown ahead: an area that damages and applies a status.
    Bomb,
    /// Teaches a recipe.
    Note,
}

/// Effects of a meal / feast (percent unless noted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BuffEffects {
    pub max_hp_pct: i32,
    pub attack_pct: i32,
    pub defence_pct: i32,
    pub speed_pct: i32,
    pub crit_pct: i32,
    /// Max HP healed every 3 seconds.
    pub regen_pct: i32,
    /// Bonus XP for gathering skills.
    pub gather_xp_pct: i32,
    /// Less hazard / heat damage (vents, spikes, slag).
    pub ward_pct: i32,
}

impl BuffEffects {
    /// Scaled by `pct` percent (tree "buff power").
    pub fn scaled(self, pct: i32) -> Self {
        let s = |v: i32| v * (100 + pct.max(0)) / 100;
        Self {
            max_hp_pct: s(self.max_hp_pct),
            attack_pct: s(self.attack_pct),
            defence_pct: s(self.defence_pct),
            speed_pct: s(self.speed_pct),
            crit_pct: s(self.crit_pct),
            regen_pct: self.regen_pct,
            gather_xp_pct: s(self.gather_xp_pct),
            ward_pct: s(self.ward_pct).min(80),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Player-facing lines (`+8% Max HP`...).
    pub fn describe(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut add = |v: i32, what: &str| {
            if v != 0 {
                out.push(format!("{v:+}% {what}"));
            }
        };
        add(self.max_hp_pct, "Max HP");
        add(self.attack_pct, "Attack");
        add(self.defence_pct, "Defence");
        add(self.speed_pct, "move speed");
        add(self.crit_pct, "crit chance");
        add(self.gather_xp_pct, "gathering XP");
        add(-self.ward_pct, "hazard and heat damage");
        if self.regen_pct > 0 {
            out.push(format!("Heal {}% Max HP every 3 s", self.regen_pct));
        }
        out
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConsumableDef {
    pub id: DefId,
    pub name: String,
    pub kind: ConsumableKind,
    /// The skill that makes it (its tree's buff power / duration apply).
    #[serde(default)]
    pub skill: String,
    #[serde(default)]
    pub secs: f32,
    #[serde(default)]
    pub value: u32,
    pub icon: String,
    #[serde(default)]
    pub effects: BuffEffects,
    /// Tonics: Max HP percent healed.
    #[serde(default)]
    pub heal: i32,
    /// Coatings / bombs: status id (`statuses.json`).
    #[serde(default)]
    pub status: String,
    /// Coatings: chance per hit, percent.
    #[serde(default)]
    pub chance: u32,
    /// Bombs: damage, percent of Attack.
    #[serde(default)]
    pub power: i32,
    #[serde(default)]
    pub radius: f32,
    /// Bombs: pins that fly out of the burst (`buffs::pins_fly`), and what each does (percent of
    /// Attack).
    #[serde(default)]
    pub pins: u32,
    #[serde(default)]
    pub pin_power: i32,
    /// Notes: the recipe id they teach.
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub blurb: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GearDef {
    pub id: DefId,
    pub name: String,
    pub slot: EquipSlot,
    #[serde(default)]
    pub class: Option<String>,
    /// Combat level needed to equip.
    pub req: u16,
    /// The item level it is made at and `base` is written for, if above `req`.
    #[serde(default)]
    pub level: Option<u16>,
    /// Appearance part variant shown (the slot's art).
    pub visual: u16,
    pub base: Vec<(Stat, i32)>,
    #[serde(default)]
    pub blurb: String,
    /// Its own icon in the atlas (else the icon of its look, `visual`).
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NodeDef {
    pub id: String,
    pub name: String,
    pub skill: String,
    pub game: GameKind,
    /// Difficulty tier 1..[`MAX_TIER`] (narrower windows, longer checks).
    pub tier: u8,
    /// Skill level needed.
    pub level: u16,
    /// Base XP per harvest (scaled with the skill's level like other flat sources).
    pub xp: f32,
    /// Seconds before this player's copy grows back.
    pub respawn: f32,
    /// Hit while harvesting = the harvest is lost (otherwise progress is kept a moment).
    #[serde(default)]
    pub fragile: bool,
    /// (item, min, max) per harvest.
    #[serde(default)]
    pub r#yield: Option<(DefId, u16, u16)>,
    /// Extra finds: (item, per mille).
    #[serde(default)]
    pub extra: Vec<(DefId, u32)>,
    /// Rare finds (gems, trinkets): (item, per mille), raised by quality and trees.
    #[serde(default)]
    pub rare: Vec<(DefId, u32)>,
    /// Pools: (item, min skill level, weight).
    #[serde(default)]
    pub catches: Vec<(DefId, u16, u32)>,
    /// (props sheet, animation) of the node.
    pub sprite: (String, String),
}

impl NodeDef {
    /// Every item this node can give.
    pub fn outputs(&self) -> Vec<DefId> {
        let mut v: Vec<DefId> = self.r#yield.iter().map(|y| y.0).collect();
        v.extend(self.extra.iter().map(|e| e.0));
        v.extend(self.rare.iter().map(|e| e.0));
        v.extend(self.catches.iter().map(|c| c.0));
        v
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FishDef {
    pub item: DefId,
    /// How hard it pulls (tension per second during a pull).
    pub pull: f32,
    /// Width of the good tension band (0..1).
    pub band: f32,
    /// Distance multiplier (longer fights).
    pub fight: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StationDef {
    pub id: String,
    pub name: String,
    pub skill: String,
    pub sprite: String,
    #[serde(default)]
    pub blurb: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StrikeTuning {
    pub period: f32,
    pub speedup_pct: f32,
    pub zone: f32,
    pub zone_per_tier: f32,
    pub perfect_frac: f32,
    pub swings_extra: u8,
    /// The rhythm never gets quicker than this share of the starting period (%).
    #[serde(default = "default_min_period_pct")]
    pub min_period_pct: f32,
    /// The sweet spot / its bright centre always stay open at least this long per pass (ms),
    /// however quick the marker (scaled up by the tree's wider windows).
    #[serde(default = "default_min_good_ms")]
    pub min_good_ms: f32,
    #[serde(default = "default_min_perfect_ms")]
    pub min_perfect_ms: f32,
}

fn default_min_period_pct() -> f32 {
    70.0
}
fn default_min_good_ms() -> f32 {
    110.0
}
fn default_min_perfect_ms() -> f32 {
    45.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct CutTuning {
    pub period: f32,
    pub window: f32,
    pub window_per_tier: f32,
    pub bruise_pct: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReelTuning {
    pub reel_rate: f32,
    pub slack_rate: f32,
    pub give_line: f32,
    pub slack_limit: f32,
    pub reel_speed: f32,
    pub pull_every: f32,
    pub pull_secs: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PryTuning {
    pub step_secs: f32,
    pub step_per_tier: f32,
    pub jam_pct: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FocusTuning {
    pub period: f32,
    pub zone: f32,
    pub perfect_frac: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tuning {
    pub strike: StrikeTuning,
    pub cut: CutTuning,
    pub reel: ReelTuning,
    pub pry: PryTuning,
    pub focus: FocusTuning,
}

#[derive(Debug, Clone, Deserialize)]
struct ProfFile {
    rich_pct: u32,
    rich_yield_mul: u16,
    rich_xp_pct: u32,
    near_ally_radius: f32,
    near_ally_xp: f32,
    camp_radius: f32,
    quality_xp_min_pct: u32,
    tuning: Tuning,
    stations: Vec<StationDef>,
    materials: Vec<MaterialDef>,
    consumables: Vec<ConsumableDef>,
    gear: Vec<GearDef>,
    fish: Vec<FishDef>,
    nodes: Vec<NodeDef>,
}

#[derive(Debug, Clone)]
pub struct ProfCatalog {
    /// Chance a node's respawn comes back rich (double yield), percent.
    pub rich_pct: u32,
    pub rich_yield_mul: u16,
    pub rich_xp_pct: u32,
    /// Gathering near an ally trains Kinship.
    pub near_ally_radius: f32,
    pub near_ally_xp: f32,
    /// Radius of a camp-fire feast.
    pub camp_radius: f32,
    /// XP of a harvest at quality 0, percent (100 at quality 100).
    pub quality_xp_min_pct: u32,
    pub tuning: Tuning,
    pub stations: Vec<StationDef>,
    pub materials: Vec<MaterialDef>,
    pub consumables: Vec<ConsumableDef>,
    pub gear: Vec<GearDef>,
    pub fish: Vec<FishDef>,
    pub nodes: Vec<NodeDef>,
    defs: Vec<ItemDef>,
}

/// Highest node tier (10: the Eaves).
pub const MAX_TIER: u8 = 10;

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

fn leak_stats(v: &[(Stat, i32)]) -> &'static [(Stat, i32)] {
    Box::leak(v.to_vec().into_boxed_slice())
}

fn visual_slot(slot: EquipSlot) -> Option<Slot> {
    match slot {
        EquipSlot::Weapon => Some(Slot::Weapon),
        EquipSlot::Head => Some(Slot::Headgear),
        EquipSlot::Body => Some(Slot::Top),
        EquipSlot::Legs => Some(Slot::Bottom),
        EquipSlot::Back => Some(Slot::Cape),
        EquipSlot::Trinket => None,
    }
}

impl ProfCatalog {
    pub fn parse(text: &str) -> Result<Self, String> {
        let f: ProfFile =
            serde_json::from_str(text).map_err(|e| format!("professions.json: {e}"))?;
        let mut defs = Vec::new();
        for m in &f.materials {
            defs.push(ItemDef {
                id: m.id,
                name: leak(&m.name),
                kind: ItemKind::Material,
                level_req: 1,
                base: &[],
                base_level: 1,
                visual: None,
                max_stack: 99,
                blurb: leak(&m.blurb),
            });
        }
        for c in &f.consumables {
            if c.kind == ConsumableKind::Feast {
                continue;
            }
            let effect = match c.kind {
                ConsumableKind::Tonic => PotionEffect::Heal(c.heal),
                _ => PotionEffect::Prof(c.id),
            };
            defs.push(ItemDef {
                id: c.id,
                name: leak(&c.name),
                kind: ItemKind::Potion(effect),
                level_req: 1,
                base: &[],
                base_level: 1,
                visual: None,
                max_stack: if c.kind == ConsumableKind::Note {
                    5
                } else {
                    20
                },
                blurb: leak(&c.blurb),
            });
        }
        for g in &f.gear {
            let class = match &g.class {
                Some(k) => Some(
                    WeaponClass::ALL
                        .into_iter()
                        .find(|c| class_key(*c) == k)
                        .ok_or_else(|| format!("gear {}: unknown class {k}", g.id))?,
                ),
                None => None,
            };
            defs.push(ItemDef {
                id: g.id,
                name: leak(&g.name),
                kind: ItemKind::Equip {
                    slot: g.slot,
                    class,
                },
                level_req: g.req,
                base: leak_stats(&g.base),
                base_level: g.level.unwrap_or(g.req),
                visual: visual_slot(g.slot).map(|s| (s, g.visual)),
                max_stack: 1,
                blurb: leak(&g.blurb),
            });
        }
        let cat = Self {
            rich_pct: f.rich_pct,
            rich_yield_mul: f.rich_yield_mul.max(1),
            rich_xp_pct: f.rich_xp_pct,
            near_ally_radius: f.near_ally_radius,
            near_ally_xp: f.near_ally_xp,
            camp_radius: f.camp_radius,
            quality_xp_min_pct: f.quality_xp_min_pct.min(100),
            tuning: f.tuning,
            stations: f.stations,
            materials: f.materials,
            consumables: f.consumables,
            gear: f.gear,
            fish: f.fish,
            nodes: f.nodes,
            defs,
        };
        cat.validate()?;
        Ok(cat)
    }

    /// Ids in range and unique (also against the older catalogues), nodes well-formed, every
    /// node output an existing item, every pool catch a known fish, gear in its id block.
    fn validate(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for d in &self.defs {
            if !(PROF_ITEM_MIN..=PROF_ITEM_MAX).contains(&d.id) || !seen.insert(d.id) {
                return Err(format!("item {}: id out of range or repeated", d.id));
            }
            if crate::logic::items::ITEM_DB.iter().any(|o| o.id == d.id) {
                return Err(format!("item {} collides with the item catalogue", d.id));
            }
        }
        let block_ok = |id: DefId, lo: DefId, hi: DefId| (lo..=hi).contains(&id);
        for m in &self.materials {
            if !block_ok(m.id, 1000, 1199) {
                return Err(format!("material {} outside 1000-1199", m.id));
            }
        }
        for c in &self.consumables {
            let ok = match c.kind {
                ConsumableKind::Meal | ConsumableKind::Feast => block_ok(c.id, 1200, 1299),
                ConsumableKind::Tonic | ConsumableKind::Coating | ConsumableKind::Bomb => {
                    block_ok(c.id, 1300, 1349)
                }
                ConsumableKind::Note => block_ok(c.id, 1350, 1399),
            };
            if !ok {
                return Err(format!("consumable {} outside its id block", c.id));
            }
            if matches!(c.kind, ConsumableKind::Meal | ConsumableKind::Feast)
                && (c.effects.is_empty() || c.secs <= 0.0)
            {
                return Err(format!("{}: a meal needs effects and secs", c.name));
            }
            if matches!(c.kind, ConsumableKind::Coating | ConsumableKind::Bomb)
                && c.status.is_empty()
            {
                return Err(format!("{}: needs a status", c.name));
            }
            if c.kind == ConsumableKind::Note && c.recipe.is_empty() {
                return Err(format!("{}: a note needs a recipe", c.name));
            }
        }
        for g in &self.gear {
            if g.level.is_some_and(|l| l < g.req) {
                return Err(format!("{}: made below the level it is worn at", g.name));
            }
        }
        for g in &self.gear {
            let ok = if g.slot == EquipSlot::Weapon {
                block_ok(g.id, 1400, 1499) && g.class.is_some()
            } else {
                block_ok(g.id, 1500, 1599) && g.class.is_none()
            };
            if !ok {
                return Err(format!("gear {}: id block / class", g.id));
            }
        }
        let mut nids = BTreeSet::new();
        for n in &self.nodes {
            if !nids.insert(n.id.as_str()) {
                return Err(format!("node {} repeated", n.id));
            }
            let expected = match n.skill.as_str() {
                ids::DELVING => GameKind::Strike,
                ids::FORAGING => GameKind::Cut,
                ids::ANGLING => GameKind::Reel,
                ids::SCROUNGING => GameKind::Pry,
                s => return Err(format!("node {}: unknown skill {s}", n.id)),
            };
            if n.game != expected || !(1..=MAX_TIER).contains(&n.tier) || n.xp <= 0.0 {
                return Err(format!("node {}: game / tier / xp", n.id));
            }
            if (n.game == GameKind::Reel) != !n.catches.is_empty()
                || (n.game != GameKind::Reel && n.r#yield.is_none())
            {
                return Err(format!("node {}: pools need catches, others a yield", n.id));
            }
            for (c, _, w) in &n.catches {
                if *w == 0 || self.fish(*c).is_none() {
                    return Err(format!("node {}: catch {c} (fish entry, weight)", n.id));
                }
            }
            if n.game == GameKind::Reel && !n.catches.iter().any(|(_, l, _)| *l <= n.level) {
                return Err(format!("node {}: nothing bites at its own level", n.id));
            }
            for d in n.outputs() {
                // (Not `items::item_def`: it reads this catalogue, which isn't installed yet.)
                if !crate::logic::items::ITEM_DB.iter().any(|o| o.id == d) && self.def(d).is_none()
                {
                    return Err(format!("node {}: unknown item {d}", n.id));
                }
            }
            if let Some((_, lo, hi)) = n.r#yield
                && (lo == 0 || hi < lo)
            {
                return Err(format!("node {}: yield range", n.id));
            }
        }
        let mut sids = BTreeSet::new();
        for s in &self.stations {
            if !sids.insert(s.id.as_str()) {
                return Err(format!("station {} repeated", s.id));
            }
        }
        Ok(())
    }

    pub fn def(&self, id: DefId) -> Option<&ItemDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    pub fn defs(&self) -> &[ItemDef] {
        &self.defs
    }

    pub fn node(&self, id: &str) -> Option<&NodeDef> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn station(&self, id: &str) -> Option<&StationDef> {
        self.stations.iter().find(|s| s.id == id)
    }

    pub fn material(&self, id: DefId) -> Option<&MaterialDef> {
        self.materials.iter().find(|m| m.id == id)
    }

    pub fn consumable(&self, id: DefId) -> Option<&ConsumableDef> {
        self.consumables.iter().find(|c| c.id == id)
    }

    pub fn gear_def(&self, id: DefId) -> Option<&GearDef> {
        self.gear.iter().find(|g| g.id == id)
    }

    pub fn fish(&self, item: DefId) -> Option<&FishDef> {
        self.fish.iter().find(|f| f.item == item)
    }

    /// Base coin value of a professions item (materials / consumables; gear is priced as gear).
    pub fn value(&self, id: DefId) -> Option<u32> {
        self.material(id)
            .map(|m| m.value)
            .or_else(|| self.consumable(id).map(|c| c.value))
    }

    /// Icon atlas key (`assets/ui/ui.json`, tools/artgen `icon_names.py`).
    pub fn icon(&self, id: DefId) -> Option<&str> {
        self.material(id)
            .map(|m| m.icon.as_str())
            .or_else(|| self.consumable(id).map(|c| c.icon.as_str()))
            .or_else(|| {
                self.gear
                    .iter()
                    .find(|g| g.id == id)
                    .and_then(|g| g.icon.as_deref())
            })
    }

    /// Nodes of a skill, lowest level first.
    pub fn nodes_of(&self, skill: &str) -> Vec<&NodeDef> {
        let mut v: Vec<&NodeDef> = self.nodes.iter().filter(|n| n.skill == skill).collect();
        v.sort_by_key(|n| n.level);
        v
    }

    /// Per-skill node levels (the "tiers" a skill opens).
    pub fn tier_levels(&self) -> BTreeMap<String, Vec<u16>> {
        let mut m: BTreeMap<String, Vec<u16>> = BTreeMap::new();
        for n in &self.nodes {
            m.entry(n.skill.clone()).or_default().push(n.level);
        }
        for v in m.values_mut() {
            v.sort_unstable();
        }
        m
    }
}

static CATALOG: OnceLock<ProfCatalog> = OnceLock::new();

/// Installs the catalogue from the game's data file (call once at startup).
pub fn install(text: &str) -> Result<(), String> {
    let cat = ProfCatalog::parse(text)?;
    CATALOG
        .set(cat)
        .map_err(|_| "professions catalogue already installed".to_owned())
}

pub fn prof() -> &'static ProfCatalog {
    CATALOG.get_or_init(|| {
        ProfCatalog::parse(PROFESSIONS_EMBEDDED).expect("embedded professions.json parses")
    })
}

/// Item definition of a professions item (`None` outside its id range).
pub fn prof_item_def(id: DefId) -> Option<&'static ItemDef> {
    if !(PROF_ITEM_MIN..=PROF_ITEM_MAX).contains(&id) {
        return None;
    }
    prof().def(id)
}

/// Tooltip lines of a professions consumable (`fine`: made fine, +20%).
pub fn consumable_tooltip(id: DefId, fine: bool) -> Vec<(String, crate::logic::items::Tone)> {
    use crate::logic::items::Tone;
    let Some(c) = prof().consumable(id) else {
        return vec![("Consumable".to_owned(), Tone::Dim)];
    };
    let kind = match c.kind {
        ConsumableKind::Meal => "Meal - use to eat (one at a time)",
        ConsumableKind::Feast => "Feast",
        ConsumableKind::Tonic => "Tonic",
        ConsumableKind::Coating => "Weapon coating - use to apply",
        ConsumableKind::Bomb => "Bomb - use to throw ahead",
        ConsumableKind::Note => "Recipe note - use to learn",
    };
    let mut out = vec![(kind.to_owned(), Tone::Dim)];
    let (effects, secs) = super::buffs::potency(c, fine, 0, 0);
    for l in effects.describe() {
        out.push((l, Tone::Good));
    }
    match c.kind {
        ConsumableKind::Meal | ConsumableKind::Feast => {
            out.push((format!("Lasts {:.0} min", (secs / 60.0).ceil()), Tone::Dim));
        }
        ConsumableKind::Coating => {
            out.push((
                format!("{}% chance per hit: {}", c.chance, c.status),
                Tone::Good,
            ));
            out.push((format!("Lasts {:.0} s", secs.max(c.secs)), Tone::Dim));
        }
        ConsumableKind::Bomb => {
            out.push((
                format!("{}% Attack + {} in an area", c.power, c.status),
                Tone::Good,
            ));
            if c.pins > 0 {
                out.push((
                    format!("{} pins, {}% Attack each", c.pins, c.pin_power),
                    Tone::Good,
                ));
            }
        }
        _ => {}
    }
    if fine {
        out.push(("Fine: 20% stronger and longer".to_owned(), Tone::Good));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_parses_and_validates() {
        let c = ProfCatalog::parse(PROFESSIONS_EMBEDDED).unwrap();
        for skill in ids::GATHERING {
            assert!(c.nodes_of(skill).len() >= 4, "{skill}: tiers");
            assert_eq!(c.nodes_of(skill)[0].level, 1, "{skill}: a level-1 node");
        }
        assert!(c.station("campfire").is_some() && c.station("kitchen").is_some());
        // Every crafted weapon class has tiers II to VII (tempered .. daybright).
        for cls in WeaponClass::ALL {
            let n = c
                .gear
                .iter()
                .filter(|g| g.class.as_deref() == Some(class_key(cls)))
                .count();
            assert_eq!(n, 6, "{cls:?}");
        }
        assert!(prof_item_def(1001).is_some() && prof_item_def(955).is_none());
    }

    #[test]
    fn bad_data_is_rejected() {
        let bad = PROFESSIONS_EMBEDDED.replacen("\"id\": 1002,", "\"id\": 1001,", 1);
        assert!(ProfCatalog::parse(&bad).is_err(), "repeated id");
        let bad = PROFESSIONS_EMBEDDED.replacen("\"game\": \"strike\"", "\"game\": \"cut\"", 1);
        assert!(
            ProfCatalog::parse(&bad).is_err(),
            "wrong game for the skill"
        );
        let bad = PROFESSIONS_EMBEDDED.replacen("[955, 1, 2]", "[4242, 1, 2]", 1);
        assert!(ProfCatalog::parse(&bad).is_err(), "unknown yield item");
        let bad = PROFESSIONS_EMBEDDED.replacen("\"id\": 1001,", "\"id\": 955,", 1);
        assert!(
            ProfCatalog::parse(&bad).is_err(),
            "id clash with the base catalogue"
        );
    }

    #[test]
    fn buff_scaling_and_text() {
        let b = BuffEffects {
            attack_pct: 10,
            ward_pct: 70,
            regen_pct: 1,
            ..Default::default()
        };
        let s = b.scaled(20);
        assert_eq!(s.attack_pct, 12);
        assert_eq!(s.ward_pct, 80, "ward capped");
        assert_eq!(s.regen_pct, 1);
        assert!(b.describe().iter().any(|l| l.contains("Attack")));
    }
}
